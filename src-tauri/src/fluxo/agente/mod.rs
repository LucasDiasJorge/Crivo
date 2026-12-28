//! Rodar um agente de IA e pôr a resposta dele na task.
//!
//! `Cena::preparar` reúne e confere tudo sem gastar nada; `Cena::pedido` monta o que vai
//! para a ferramenta (`cena.rs`); `Cena::rodar` executa; e `Cena::aplicar` relê a task (você pode ter
//! mexido nela enquanto a IA trabalhava) e aplica a resposta sobre o que ela é agora.

mod cena;

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{subir_para_o_qa, verificar, visao, VisaoTask};
use crate::ambiente;
use crate::andamento::{Andamento, Mascarado, Passos};
use crate::conferido;
use crate::erro::{Erro, Resultado};
use crate::ferramentas::{self, Pedido, Saida};
use crate::modelo::{agora, Execucao, Interrompida, RelatoImplementacao, Task};
use crate::multiprojeto;
use crate::prompts::Acao;
use crate::scripts::Rodador;
use crate::spec;
use crate::{armazem, regra, saidas, scripts_da_task, tentativas, voltar_atras};

#[cfg(test)]
pub(super) use cena::conferir_pre_condicoes;
use cena::Cena;
pub(crate) use cena::faltam_no_qa;
pub(super) use cena::teto_da_task;

/// Roda um agente para a ação pedida e aplica a resposta na task.
pub fn executar(projeto: &Path, dir_app: &Path, id: &str, acao: Acao, instrucao: &str, andamento: &dyn Andamento) -> Resultado<VisaoTask> {
    let cena = Cena::preparar(projeto, id, acao, instrucao)?;
    let andamento = &Mascarado { dentro: andamento, vars: &cena.vars };
    // O código que o Revisor e o QA vão ver: é para ele que o resultado vale.
    let conferencia = cena.conferencia().map(|qual| (qual, conferido::antes(&cena.membros)));
    // O QA testa com o projeto no ar: ele sobe agora e cai no `drop`.
    let no_ar = if cena.testando() { subir_para_o_qa(cena.codigo(), &cena.config, &cena.vars, andamento)? } else { None };
    let pedido = cena.pedido(dir_app, no_ar.as_ref())?;
    let retrato = cena.retratar(andamento);
    let passos = Passos::de(andamento);
    let mut resultado = cena.rodar(pedido, &passos);
    let conferida = match &mut resultado {
        Ok(Saida { ok: true, estruturado: Some(valor), .. }) => cena.conferir_resposta(valor, andamento),
        _ => Ok(()),
    };
    drop(no_ar);

    let mut task = armazem::ler_task(projeto, id)?;
    let (relato_antes, primeira, perguntas_antes) = (task.implementacao.clone(), task.codigo_alterado_em.is_none(), task.perguntas.len());
    if cena.perfil.edita_codigo {
        // Mesmo que falhe no meio, o Desenvolvedor pode ter mexido no código.
        task.codigo_alterado_em = Some(agora());
    }
    let fim = cena.aplicar(resultado, conferida, &mut task)?;
    if let Fim::Entregou = fim {
        if let Some((qual, antes)) = conferencia {
            antes.guardar(&cena.membros, &task, qual);
        }
        if cena.perfil.edita_codigo {
            task.interrompida = None;
        }
    }
    armazem::gravar_task(projeto, &task)?;
    let mudou = cena.guardar(retrato, relato_antes, primeira, &task, andamento);
    match fim {
        Fim::Entregou => {}
        Fim::ForaDoFormato(erro) => return Err(erro),
        Fim::Caiu { erro, motivo } => {
            // O que ficou pela metade, para a próxima continuar dali. Só de quem mexe no
            // código: os outros não deixam nada na pasta.
            if cena.perfil.edita_codigo {
                let motivo = if andamento.parou() { "o dev parou".to_string() } else { motivo };
                task.interrompida = Some(Interrompida { acao: acao.id().into(), em: agora(), motivo, passos: passos.ultimos(), arquivos: mudou });
                armazem::gravar_task(projeto, &task)?;
            }
            return Err(erro);
        }
    }
    // Se ele parou para perguntar, a pergunta não espera os testes.
    if cena.perfil.edita_codigo && task.perguntas.len() == perguntas_antes {
        task = cena.testar_o_projeto(task, andamento)?;
    }
    visao(projeto, task)
}

/// Como a execução terminou.
enum Fim {
    Entregou,
    /// Terminou, mas a resposta não serve: não há de onde continuar.
    ForaDoFormato(Erro),
    /// Não chegou ao fim.
    Caiu { erro: Erro, motivo: String },
}

impl Cena<'_> {
    /// Roda o pedido, tentando de novo o que passa com o tempo. Tudo o que volta passa
    /// pela máscara: o valor de um segredo vira ‹NOME›.
    fn rodar(&self, pedido: Pedido, passos: &Passos) -> Resultado<Saida> {
        let (teto, ja_gasto) = (teto_da_task(&self.task, &self.config), self.task.custo_total());
        let politica = tentativas::Politica {
            vezes: self.config.tentativas,
            passou_do_teto: &|gasto| teto > 0.0 && ja_gasto + gasto >= teto,
            retomar: self.perfil.edita_codigo.then_some(self.acao),
        };
        // Onde o chat do VS Code grava a resposta (as outras ferramentas não usam).
        let arquivo = armazem::pasta_task(self.projeto, self.id)?.join(format!(".resposta-{}.json", self.acao.id()));
        tentativas::repetir(&politica, pedido, passos, |pedido| {
            let mut s = ferramentas::executar(self.ajustes.ferramenta, pedido, &arquivo, passos)?;
            if let Some(valor) = s.estruturado.as_mut() {
                ambiente::mascarar_json(valor, &self.vars);
            }
            s.texto = ambiente::mascarar(&s.texto, &self.vars);
            s.erro = ambiente::mascarar(&s.erro, &self.vars);
            Ok(s)
        })
    }

    /// O que o app faz com a resposta antes de ela entrar na task: os scripts do QA e do
    /// Roteirista viram arquivo, e quem dá o resultado do QA é o app, rodando os dele.
    fn conferir_resposta(&self, valor: &mut Value, andamento: &dyn Andamento) -> Resultado<()> {
        let playwright = if self.testando() { self.playwright.clone() } else { None };
        let rodador = Rodador { projeto: self.projeto, codigo: self.codigo(), playwright, task_id: self.id, vars: &self.vars, andamento };
        if self.acao == Acao::Scripts {
            return scripts_da_task::gravar_resposta(&rodador, valor);
        }
        if self.testando() {
            rodador.conferir_resposta(valor, &self.spec, self.task.qa.last(), self.acao == Acao::RetestarQa);
        }
        Ok(())
    }

    /// Põe a resposta na task (a de agora) e registra a execução. `conferida`: os scripts
    /// pedidos viraram arquivo? Se um não serviu, nada entra na task.
    fn aplicar(&self, resultado: Resultado<Saida>, conferida: Resultado<()>, task: &mut Task) -> Resultado<Fim> {
        let nome = self.perfil.nome;
        let saida = match resultado {
            Ok(s) => s,
            Err(erro) => {
                task.registrar(format!("{nome} não rodou: {erro}"));
                return Ok(Fim::Caiu { motivo: erro.to_string(), erro });
            }
        };
        let mut execucao = Execucao {
            papel: self.acao.papel(),
            ferramenta: self.ajustes.ferramenta,
            acao: self.acao.id().into(),
            em: agora(),
            modelo: self.ajustes.modelo.clone(),
            ok: saida.ok,
            custo_usd: saida.custo_usd,
            tokens_entrada: saida.tokens_entrada,
            tokens_saida: saida.tokens_saida,
            duracao_ms: saida.duracao_ms,
            erro: saida.erro.clone(),
        };
        let fim = if let (Some(valor), true) = (&saida.estruturado, saida.ok) {
            let spec = spec::analisar(&armazem::ler_spec(self.projeto, self.id)?);
            match conferida.and_then(|()| saidas::aplicar(self.acao, valor, task, &spec)) {
                Ok(frase) => {
                    task.registrar(frase);
                    Fim::Entregou
                }
                Err(e) => {
                    (execucao.ok, execucao.erro) = (false, e.to_string());
                    task.registrar(format!("{nome}: {e}"));
                    Fim::ForaDoFormato(e)
                }
            }
        } else {
            let motivo = por_que_nao_entregou(&saida);
            task.registrar(format!("{nome} não entregou: {motivo}"));
            let erro = regra!("O {nome} não entregou a resposta: {motivo}");
            if saida.ok { Fim::ForaDoFormato(erro) } else { Fim::Caiu { erro, motivo: saida.erro } }
        };
        task.execucoes.push(execucao);
        Ok(fim)
    }

    /// O código como está agora, para dar para desfazer. Sem ele a execução segue.
    fn retratar(&self, andamento: &dyn Andamento) -> Option<voltar_atras::Antes> {
        if !self.perfil.edita_codigo {
            return None;
        }
        let pastas: Vec<PathBuf> = multiprojeto::pastas_com_codigo(&self.membros);
        voltar_atras::antes(self.projeto, self.id, &pastas).unwrap_or_else(|e| {
            andamento.conta(format!("Não vai dar para desfazer esta execução: {e}"));
            None
        })
    }

    /// Guarda o que a execução mudou no código, mesmo que ela tenha falhado ou sido
    /// parada, e diz os nomes dos arquivos.
    fn guardar(&self, retrato: Option<voltar_atras::Antes>, relato_antes: Option<RelatoImplementacao>, primeira: bool, task: &Task, andamento: &dyn Andamento) -> Vec<String> {
        let Some(retrato) = retrato else { return Vec::new() };
        retrato.guardar(self.projeto, self.id, self.acao.id(), relato_antes, task.implementacao.clone(), primeira).unwrap_or_else(|e| {
            andamento.conta(format!("Não vai dar para desfazer esta execução: {e}"));
            Vec::new()
        })
    }

    /// O Desenvolvedor mudou o código: o app roda os testes do projeto na hora, sem IA,
    /// em vez de acreditar que ele rodou. O que ele fez já está gravado: se os testes não
    /// rodarem, ou se você parar, o gate pede para rodar de novo.
    fn testar_o_projeto(&self, task: Task, andamento: &dyn Andamento) -> Resultado<Task> {
        let comandos: Vec<String> = self.config.provas().into_iter().map(|p| p.comando).collect();
        if comandos.is_empty() || andamento.parou() {
            return Ok(task);
        }
        andamento.conta(format!("Rodando os testes do projeto: `{}`", comandos.join(" · ")));
        match verificar(self.projeto, self.id, &self.vars, andamento) {
            Ok(Some(conferida)) => {
                let passou = conferida.verificacao.as_ref().is_some_and(|v| v.ok);
                andamento.conta(if passou { "Os testes do projeto passaram." } else { "Os testes do projeto falharam." }.into());
                return Ok(conferida);
            }
            Ok(None) => andamento.conta("Você parou os testes do projeto: o gate vai pedir para rodar de novo.".into()),
            Err(e) => andamento.conta(format!("Os testes do projeto não rodaram: {e}")),
        }
        // Relê: durante os testes, você pode ter mudado algo na task.
        armazem::ler_task(self.projeto, self.id)
    }
}

pub(crate) fn por_que_nao_entregou(saida: &Saida) -> String {
    if tentativas::barrada(saida) {
        "o filtro de conteúdo do serviço de IA barrou o que o modelo escreveu. Troque o modelo dele em Equipe. Se continuar, tire da spec os trechos longos colados e confira o CLAUDE.md e os anexos".to_string()
    } else if !saida.erro.is_empty() {
        saida.erro.clone()
    } else if !saida.texto.trim().is_empty() {
        // Respondeu em texto livre em vez do JSON: mostra o começo.
        let inicio: String = saida.texto.chars().take(200).collect();
        format!("respondeu fora do formato pedido: \"{}\"", inicio.trim())
    } else {
        "a resposta não veio no formato pedido".to_string()
    }
}

/// Libera mais gasto só para esta task.
pub fn liberar_teto(projeto: &Path, id: &str, teto_usd: f64) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    if !teto_usd.is_finite() || teto_usd <= task.custo_total() {
        return Err(regra!("O novo teto precisa ser maior que o que a task já gastou (US$ {:.2}).", task.custo_total()));
    }
    task.teto_usd = Some(teto_usd);
    task.registrar(format!("Teto de gasto da task: US$ {teto_usd:.2}."));
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

/// A próxima execução começa do zero, sem saber da que parou no meio.
pub fn esquecer_interrompida(projeto: &Path, id: &str) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    task.interrompida = None;
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

#[cfg(test)]
mod testes;
