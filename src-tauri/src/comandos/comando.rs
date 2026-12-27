//! O que é um comando (`Comando`) e o que ele recebe (`Pedido`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tauri_plugin_opener::OpenerExt;

use super::execucao::Trabalho;
use super::Json;
use crate::erro::{Erro, Resultado};
use crate::processo::{ProcessoAtual, Reserva};
use crate::remoto::EVENTO_REMOTO;
use crate::{armazem, regra, workspace};

/// Quem pediu, e com quais argumentos (os nomes são os do TypeScript).
pub struct Pedido<'a> {
    pub app: &'a AppHandle,
    /// A pasta de dados do app: recentes, biblioteca, preferências.
    pub dir: PathBuf,
    args: &'a Value,
    /// `None` quando o pedido veio da rede.
    janela: Option<&'a WebviewWindow>,
}

impl<'a> Pedido<'a> {
    pub fn novo(app: &'a AppHandle, janela: Option<&'a WebviewWindow>, args: &'a Value) -> Resultado<Self> {
        Ok(Pedido { app, dir: app.path().app_config_dir()?, args, janela })
    }

    pub fn da_rede(&self) -> bool {
        self.janela.is_none()
    }

    pub fn janela(&self) -> Resultado<&WebviewWindow> {
        self.janela.ok_or_else(|| regra!("Só a janela pode pedir isso."))
    }

    /// Um argumento, já no tipo certo. Para um que pode faltar, peça `Option`.
    pub fn arg<T: Deserialize<'a>>(&self, nome: &str) -> Resultado<T> {
        T::deserialize(self.args.get(nome).unwrap_or(&Value::Null)).map_err(|_| regra!("Falta o argumento \"{nome}\"."))
    }

    pub fn task_id(&self) -> Resultado<&'a str> {
        Ok(self.arg::<Option<&str>>("task_id")?.unwrap_or_default())
    }

    /// A pasta do projeto. Pela rede, só um que o dono do PC já abriu, um workspace dele
    /// ou um projeto que ele pôs num workspace.
    pub fn projeto(&self) -> Resultado<PathBuf> {
        let pasta: &str = self.arg("pasta")?;
        let conhecido = || armazem::ler_recentes(&self.dir).iter().any(|p| p == pasta) || workspace::eh_workspace(Path::new(pasta)) || !workspace::do_projeto(Path::new(pasta)).is_empty();
        if self.da_rede() && !conhecido() {
            return Err(regra!("Abra este projeto no Crivo do PC primeiro."));
        }
        armazem::validar_projeto(pasta)
    }

    /// Ocupa a vaga única dos agentes: o código e a task não mudam embaixo de ninguém.
    pub fn ocupar(&self, com_o_que: &str) -> Resultado<Reserva<'a>> {
        self.app.state::<ProcessoAtual>().inner().reservar(com_o_que)
    }

    /// Abre um arquivo ou uma pasta no programa padrão.
    pub fn abrir(&self, caminho: &Path) -> Resultado<()> {
        self.app.opener().open_path(caminho.display().to_string(), None::<&str>).map_err(|e| Erro::Tauri(e.to_string()))
    }

    /// Conta à janela principal o que mudou sem ela (pelo celular, outro PC ou widget).
    pub fn avisar_a_principal(&self, tipo: &str) -> Resultado<()> {
        let task_id = self.task_id()?;
        if !task_id.is_empty() && self.janela.is_none_or(|j| j.label() != "main") {
            self.app.emit(EVENTO_REMOTO, json!({ "tipo": tipo, "task_id": task_id }))?;
        }
        Ok(())
    }
}

type Fazer = Box<dyn Fn(&Pedido) -> Resultado<Json> + Send + Sync>;

pub struct Comando {
    pub nome: &'static str,
    fazer: Fazer,
    /// A rede não pode pedir, por este motivo (vazio: sem um motivo próprio).
    so_no_pc: Option<&'static str>,
    /// Responde esta máquina, mesmo quando ela controla outro PC.
    pub fica_aqui: bool,
    pub demora: bool,
}

/// O comando mais simples: recebe o pedido e devolve algo que vira JSON.
pub fn comando<T: Serialize>(nome: &'static str, f: impl Fn(&Pedido) -> Resultado<T> + Send + Sync + 'static) -> Comando {
    Comando { nome, fazer: Box::new(move |p| Ok(serde_json::to_string(&f(p)?)?)), so_no_pc: None, fica_aqui: false, demora: false }
}

/// Trabalha num projeto (o argumento `pasta`).
pub fn do_projeto<T: Serialize>(nome: &'static str, f: impl Fn(&Pedido, &Path) -> Resultado<T> + Send + Sync + 'static) -> Comando {
    comando(nome, move |p| f(p, &p.projeto()?))
}

/// Lê algo de uma task (`pasta` e `task_id`).
pub fn le_task<T: Serialize>(nome: &'static str, f: impl Fn(&Pedido, &Path, &str) -> Resultado<T> + Send + Sync + 'static) -> Comando {
    do_projeto(nome, move |p, projeto| f(p, projeto, p.task_id()?))
}

/// Muda uma task: se quem pediu não foi a janela principal, ela fica sabendo.
pub fn muda_task<T: Serialize>(nome: &'static str, f: impl Fn(&Pedido, &Path, &str) -> Resultado<T> + Send + Sync + 'static) -> Comando {
    le_task(nome, move |p, projeto, id| {
        let resposta = f(p, projeto, id)?;
        p.avisar_a_principal("mudou")?;
        Ok(resposta)
    })
}

/// Um trabalho que leva minutos. `preparar` confere os argumentos. A janela espera o fim;
/// quem pede pela rede recebe "iniciado" e acompanha pelo diário.
pub fn demora<T: Serialize + 'static>(nome: &'static str, preparar: impl Fn(&Pedido) -> Resultado<Trabalho<T>> + Send + Sync + 'static) -> Comando {
    let fazer = move |p: &Pedido| {
        if !p.da_rede() {
            return preparar(p)?.rodar(p.app, false);
        }
        if let Some(em_andamento) = p.app.state::<ProcessoAtual>().ocupado() {
            return Err(regra!("Já há uma execução em andamento no PC ({em_andamento})."));
        }
        let (trabalho, app) = (preparar(p)?, p.app.clone());
        std::thread::spawn(move || trabalho.rodar(&app, true));
        Ok(json!({ "iniciado": true }).to_string())
    };
    Comando { nome, fazer: Box::new(fazer), so_no_pc: None, fica_aqui: false, demora: true }
}

/// A recusa de um comando que a rede não tem.
pub fn sem_acesso(nome: &str) -> Erro {
    regra!("\"{nome}\" não está disponível pelo acesso remoto.")
}

impl Comando {
    pub fn so_no_pc(self, motivo: &'static str) -> Self {
        Comando { so_no_pc: Some(motivo), ..self }
    }

    /// Cada PC responde o seu, mesmo quando controla outro.
    pub fn de_cada_pc(self) -> Self {
        Comando { fica_aqui: true, ..self }
    }

    /// Fala do que está na frente de quem usa este PC: não vai para o outro nem vem da rede.
    pub fn desta_maquina(self) -> Self {
        self.de_cada_pc().so_no_pc("")
    }

    /// Só com nada rodando: ocupa a vaga dos agentes enquanto trabalha.
    pub fn ocupando(self, com_o_que: &'static str) -> Self {
        let fazer = self.fazer;
        Comando {
            fazer: Box::new(move |p| {
                let _vaga = p.ocupar(com_o_que)?;
                fazer(p)
            }),
            ..self
        }
    }

    pub fn atender(&self, p: &Pedido) -> Resultado<Json> {
        match self.so_no_pc.filter(|_| p.da_rede()) {
            None => (self.fazer)(p),
            Some("") => Err(sem_acesso(self.nome)),
            Some(motivo) => Err(Erro::Regra(motivo.into())),
        }
    }
}
