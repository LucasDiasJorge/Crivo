//! O caminho único de um trabalho que demora (agente, testes, script, merge): ocupa a
//! vaga, conta cada linha na janela e no diário, avisa quando termina e libera a vaga.

use std::path::PathBuf;

use serde::Serialize;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

use super::comando::Pedido;
use super::Json;
use crate::andamento::Andamento;
use crate::avisos::{self, Aviso, TipoDeAviso};
use crate::diario::Diario;
use crate::erro::Resultado;
use crate::fluxo::VisaoTask;
use crate::processo::{ProcessoAtual, Reserva};
use crate::remoto::EVENTO_REMOTO;
use crate::{armazem, regra, workspace};

/// Evento emitido a cada linha de uma execução (o painel e o widget escutam).
const EVENTO_PROGRESSO: &str = "progresso";

/// Em que projeto (e task, se for de uma) o trabalho acontece.
pub struct Alvo {
    pub dir: PathBuf,
    pub projeto: PathBuf,
    pub task_id: String,
}

type Fazer<T> = Box<dyn FnOnce(&Alvo, &dyn Andamento) -> Resultado<T> + Send>;

/// Um trabalho pronto para começar, com os argumentos já conferidos.
pub struct Trabalho<T> {
    titulo: String,
    alvo: Alvo,
    fazer: Fazer<T>,
    depois: fn(&AppHandle, &Alvo, &Resultado<T>),
}

impl<T: Serialize> Trabalho<T> {
    pub fn novo(p: &Pedido, titulo: &str, fazer: impl FnOnce(&Alvo, &dyn Andamento) -> Resultado<T> + Send + 'static) -> Resultado<Self> {
        let alvo = Alvo { dir: p.dir.clone(), projeto: p.projeto()?, task_id: p.task_id()?.to_string() };
        Ok(Trabalho { titulo: titulo.to_string(), alvo, fazer: Box::new(fazer), depois: |_, _, _| {} })
    }

    /// Bloqueia até o fim. Pedido pela rede, a janela do PC é avisada do começo e do fim
    /// (para abrir o painel e reler a task).
    pub fn rodar(self, app: &AppHandle, pela_rede: bool) -> Resultado<Json> {
        let processos = app.state::<ProcessoAtual>();
        let vaga = processos.reservar(&self.titulo)?;
        let diario = app.state::<Diario>();
        let avisar_janela = |aviso| {
            if pela_rede && !self.alvo.task_id.is_empty() {
                let _ = app.emit(EVENTO_REMOTO, aviso);
            }
        };

        diario.comecar(&self.titulo, &self.alvo.task_id);
        avisar_janela(json!({ "tipo": "inicio", "titulo": self.titulo, "task_id": self.alvo.task_id }));
        let resultado = (self.fazer)(&self.alvo, &NaTela { app, vaga: &vaga });
        let resposta = resultado.as_ref().map_err(|e| regra!("{e}")).and_then(|v| Ok(serde_json::to_string(v)?));
        diario.terminar(&resposta);
        avisar_janela(json!({ "tipo": "fim", "task_id": self.alvo.task_id, "erro": resposta.as_ref().err().map(ToString::to_string).unwrap_or_default() }));
        // Parar foi você: não há o que avisar.
        if !vaga.cancelado() {
            (self.depois)(app, &self.alvo, &resultado);
        }
        resposta
    }
}

impl Trabalho<VisaoTask> {
    /// Um agente de IA: quando termina, avisa também o canal e o celular.
    pub fn de_agente(p: &Pedido, titulo: &str, fazer: impl FnOnce(&Alvo, &dyn Andamento) -> Resultado<VisaoTask> + Send + 'static) -> Resultado<Self> {
        Ok(Trabalho { depois: avisar_fora, ..Trabalho::novo(p, titulo, fazer)? })
    }
}

/// Uma linha de progresso para as janelas. Se nenhuma ouve, tudo bem.
pub fn mostrar(app: &AppHandle, linha: &str) {
    let _ = app.emit(EVENTO_PROGRESSO, json!({ "linha": linha }));
}

/// Quem acompanha no app: a vaga (Parar), o diário (celular e widget) e a janela.
struct NaTela<'a> {
    app: &'a AppHandle,
    vaga: &'a Reserva<'a>,
}

impl Andamento for NaTela<'_> {
    fn iniciou(&self, pid: u32) {
        self.vaga.definir_pid(pid);
    }
    fn parou(&self) -> bool {
        self.vaga.cancelado()
    }
    fn conta(&self, linha: String) {
        self.app.state::<Diario>().linha(&linha);
        mostrar(self.app, &linha);
    }
}

/// Avisa o canal e o celular (avisos.rs) de que a task espera você. Só a situação: o
/// texto do erro pode ter um pedaço do código.
fn avisar_fora(app: &AppHandle, alvo: &Alvo, resultado: &Resultado<VisaoTask>) {
    let (tipo, texto) = match resultado {
        Err(_) => (TipoDeAviso::Falhou, "O agente não terminou. Veja o motivo no Crivo.".to_string()),
        Ok(v) if v.task.perguntas_abertas() > 0 => (TipoDeAviso::Pergunta, "Um agente tem uma pergunta para você.".to_string()),
        Ok(v) if v.task.proposta.is_some() => (TipoDeAviso::Terminou, "Há uma proposta esperando você.".to_string()),
        Ok(v) if v.gate.passou => (TipoDeAviso::Terminou, format!("Terminou, e o gate de {} passou.", v.task.etapa.nome())),
        Ok(v) => (TipoDeAviso::Terminou, format!("Terminou, e o gate de {} ainda não passou.", v.task.etapa.nome())),
    };
    let titulo = match resultado {
        Ok(v) => v.task.titulo.clone(),
        Err(_) => armazem::ler_task(&alvo.projeto, &alvo.task_id).map_or_else(|_| alvo.task_id.clone(), |t| t.titulo),
    };
    let aviso = Aviso { projeto: workspace::nome(&alvo.projeto), pasta: alvo.projeto.display().to_string(), task_id: alvo.task_id.clone(), titulo, texto, ..Default::default() };
    let na_frente = app.get_webview_window("main").is_some_and(|j| j.is_focused().unwrap_or(false));
    avisos::avisar(&alvo.dir, tipo, aviso, na_frente);
}
