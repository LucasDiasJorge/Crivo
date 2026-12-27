//! Gates de qualidade: o que precisa ser verdade para sair de cada etapa.
//!
//! Tudo aqui é determinístico e local: nenhuma checagem chama a IA. Validar não
//! custa token, e o mesmo estado sempre dá o mesmo resultado.
//!
//! Cada gate é uma lista de `Checagem`. As de nível `Bloqueia` impedem o avanço
//! (a não ser que o dev avance com justificativa, que fica no histórico); as de
//! nível `Aviso` só chamam a atenção.
//!
//! Para criar uma checagem nova: escreva-a na função `gate_<etapa>`, no arquivo da etapa, e
//! um teste em `testes.rs`. Não precisa mexer em mais nada: o front mostra a lista.

mod codigo;
mod especificar;
mod qa;
mod revisar;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::modelo::{AjusteCriterio, ConfigProjeto, DecisaoAchado, Etapa, Pendencia, ResultadoCriterio, Severidade, StatusCriterio, Task};
use crate::spec::{self, Criterio, Spec};
use codigo::{gate_constituicao, gate_implementar, gate_planejar, gate_verificacao};
use especificar::gate_especificar;
use qa::gate_qa;
use revisar::gate_revisar;

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Nivel {
    Bloqueia,
    Aviso,
}

#[derive(Serialize, Clone, Debug)]
pub struct Checagem {
    pub descricao: String,
    pub ok: bool,
    pub nivel: Nivel,
    /// O que falta, quando `ok` é `false`.
    pub detalhe: String,
    /// A pendência que deixou esta checagem de travar (ela vira aviso).
    pub pendencia: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct Gate {
    pub etapa: Etapa,
    /// `true` quando nenhuma checagem `Bloqueia` falhou.
    pub passou: bool,
    pub checagens: Vec<Checagem>,
    /// Os testes do projeto travam: não rodaram, falharam ou são de antes da última
    /// mudança. A tela oferece rodar (e corrigir) em qualquer etapa, do Implementar ao QA.
    pub falta_verificar: bool,
    /// O código mudou depois da última verificação, tenha ela passado ou não.
    pub verificacao_velha: bool,
    /// O código mudou depois do último QA: os scripts dele precisam rodar de novo.
    pub qa_velho: bool,
}

/// O que o gate pede de novo quando o código muda.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Conferencia {
    /// Os testes do projeto (`verificacao.rs`).
    Verificacao,
    Revisao,
    Qa,
}

/// Os arquivos que mudaram desde uma conferência (`conferido.rs` explica).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mudancas {
    /// Depois dela: ela não vale para o código de agora.
    pub depois: Vec<String>,
    /// Enquanto ela rodava: pode ter sido você, ou os próprios testes.
    pub durante: Vec<String>,
}

/// O que o app observou fora da task (no Git e no ambiente) e o gate precisa
/// saber. Quem monta é `fluxo::avaliar_gate`; aqui só se lê, e o gate segue puro.
#[derive(Debug, Clone, Default)]
pub struct Fatos {
    /// Arquivos protegidos pela Constituição que a task alterou, com o padrão.
    pub protegidos_alterados: Vec<String>,
    /// Nomes dos segredos do ambiente cujo valor apareceu no código da task.
    pub segredos_no_codigo: Vec<String>,
    /// Projetos da task que o plano não cita (task com mais de um projeto).
    pub projetos_fora_do_plano: Vec<String>,
    /// O que as migrações da task apagam: `db/002.sql (DROP TABLE clientes)`.
    pub migracoes_destrutivas: Vec<String>,
    /// O que a task quebrou no contrato da API (contrato.rs).
    pub quebras_do_contrato: Vec<String>,
    /// Por que não deu para comparar o contrato da API.
    pub contrato_ilegivel: Option<String>,
    /// A task de que esta depende e que ainda não terminou, com a etapa dela.
    pub dependencia: Option<String>,
    /// O que mudou desde cada conferência, pelo conteúdo dos arquivos. A que não
    /// está aqui não tem com o que comparar: vale a data (`Task::codigo_alterado_em`).
    pub mudancas: BTreeMap<Conferencia, Mudancas>,
}

/// A checagem dos testes do projeto. É a mesma do Implementar ao QA.
const VERIFICACAO: &str = "Verificação passou";

/// Avalia o gate da etapa em que a task está.
pub fn avaliar(task: &Task, spec: &Spec, config: &ConfigProjeto, fatos: &Fatos) -> Gate {
    // Do Implementar ao QA há código mudando.
    let mexe_no_codigo = (Etapa::Implementar..=Etapa::Qa).contains(&task.etapa);
    // Uma correção em Revisar ou no QA também pode quebrar os testes do projeto.
    let mut checagens = if mexe_no_codigo { gate_verificacao(task, config, fatos) } else { Vec::new() };
    checagens.extend(match task.etapa {
        Etapa::Especificar => gate_especificar(spec, task.pequena),
        Etapa::Planejar => gate_planejar(task, spec, fatos),
        Etapa::Implementar => gate_implementar(task, config),
        Etapa::Revisar => gate_revisar(task, config, fatos),
        Etapa::Qa => gate_qa(task, spec, fatos),
        Etapa::Concluida => Vec::new(),
    });
    // A última etapa antes do código: a task de que esta depende já terminou?
    if task.depende_de.is_some() && !mexe_no_codigo && task.proxima_etapa() == Some(Etapa::Implementar) {
        checagens.push(bloqueia(
            "A task anterior terminou",
            fatos.dependencia.is_none(),
            format!("Esta depende de {}. Termine aquela antes de mexer no código.", fatos.dependencia.clone().unwrap_or_default()),
        ));
    }
    // Em qualquer etapa: um agente perguntou e está esperando você.
    if !task.perguntas.is_empty() && task.etapa != Etapa::Concluida {
        let abertas = task.perguntas_abertas();
        checagens.push(bloqueia(
            "Perguntas dos agentes respondidas",
            abertas == 0,
            format!("{abertas} pergunta(s) esperando você. Responda no cartão de perguntas ou deixe o agente decidir."),
        ));
    }
    if mexe_no_codigo {
        checagens.extend(gate_constituicao(fatos));
    }
    soltar_as_adiadas(&mut checagens, task, mexe_no_codigo);
    let passou = checagens.iter().all(|c| c.ok || c.nivel == Nivel::Aviso);
    // Depois das pendências: o que você adiou não é mais o próximo passo.
    let falta_verificar = checagens.iter().any(|c| c.descricao == VERIFICACAO && !c.ok && c.nivel == Nivel::Bloqueia);
    let velha = |qual: Conferencia, em: &str| mudou_depois(qual, em, task, fatos).is_some();
    let verificacao_velha = mexe_no_codigo && task.verificacao.as_ref().is_some_and(|v| velha(Conferencia::Verificacao, &v.em));
    let qa_velho = task.etapa == Etapa::Qa && task.qa.last().is_some_and(|q| velha(Conferencia::Qa, &q.em));
    Gate { etapa: task.etapa, passou, checagens, falta_verificar, verificacao_velha, qa_velho }
}

/// Uma checagem que você deixou como pendência (depende de fora) não trava: vira aviso, com
/// a pendência à vista.
fn soltar_as_adiadas(checagens: &mut [Checagem], task: &Task, mexe_no_codigo: bool) {
    for c in checagens.iter_mut().filter(|c| !c.ok && c.nivel == Nivel::Bloqueia) {
        // Vale na etapa em que você a deixou. A dos testes, até o QA: a checagem é a mesma.
        let vale_aqui = |p: &Pendencia| p.etapa == task.etapa || (mexe_no_codigo && c.descricao == VERIFICACAO);
        if let Some(p) = task.pendencias.iter().find(|p| p.aberta() && vale_aqui(p) && p.refere == referencia_checagem(&c.descricao)) {
            c.nivel = Nivel::Aviso;
            c.detalhe = format!("Pendência {}: {}", p.id, p.texto);
            c.pendencia = Some(p.id.clone());
        }
    }
}

/// Como uma pendência aponta para uma checagem do gate.
pub fn referencia_checagem(descricao: &str) -> String {
    format!("gate:{descricao}")
}

fn checagem(nivel: Nivel, descricao: &str, ok: bool, detalhe: impl Into<String>) -> Checagem {
    Checagem { descricao: descricao.into(), ok, nivel, detalhe: if ok { String::new() } else { detalhe.into() }, pendencia: None }
}
fn bloqueia(descricao: &str, ok: bool, detalhe: impl Into<String>) -> Checagem {
    checagem(Nivel::Bloqueia, descricao, ok, detalhe)
}
fn aviso(descricao: &str, ok: bool, detalhe: impl Into<String>) -> Checagem {
    checagem(Nivel::Aviso, descricao, ok, detalhe)
}

/// Os ids dos critérios da spec em que `problema` acontece: `CA-01, CA-03`.
fn criterios_com(spec: &Spec, problema: impl Fn(&Criterio) -> bool) -> String {
    juntar(spec.criterios.iter().filter(|k| problema(k)).map(|k| &k.id))
}

fn juntar(ids: impl Iterator<Item = impl AsRef<str>>) -> String {
    ids.map(|i| i.as_ref().to_string()).collect::<Vec<_>>().join(", ")
}

/// O que mudou no código depois de uma conferência feita em `em`. `None` = nada:
/// ela vale. Vem vazio quando só se sabe, pela data, que o Desenvolvedor mexeu.
fn mudou_depois(qual: Conferencia, em: &str, task: &Task, fatos: &Fatos) -> Option<String> {
    match fatos.mudancas.get(&qual) {
        Some(m) => (!m.depois.is_empty()).then(|| alguns(&m.depois)),
        None => task.codigo_alterado_em.as_ref().is_some_and(|alterado| em < alterado.as_str()).then(String::new),
    }
}

/// O que mudou enquanto a conferência rodava e pode ter sido você.
fn mudou_durante(qual: Conferencia, fatos: &Fatos) -> Option<String> {
    fatos.mudancas.get(&qual).filter(|m| !m.durante.is_empty()).map(|m| alguns(&m.durante))
}

/// Os primeiros nomes da lista, para caber numa linha.
fn alguns(nomes: &[String]) -> String {
    const CABEM: usize = 3;
    let mostrados = nomes[..nomes.len().min(CABEM)].join(", ");
    match nomes.len().saturating_sub(CABEM) {
        0 => mostrados,
        resto => format!("{} (+{})", mostrados, resto),
    }
}

#[cfg(test)]
mod testes;
