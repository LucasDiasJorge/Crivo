//! A task: em que etapa está e tudo o que aconteceu nela.

use serde::{Deserialize, Serialize};

use super::*;

/// As etapas de uma task, em ordem. Cada uma tem um gate (veja `gates.rs`).
///
/// `Copy` porque é só um número por baixo: passar por valor é barato.
/// `#[serde(rename_all = "snake_case")]` grava `"especificar"`, `"qa"`… no JSON.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Etapa {
    /// `#[default]`: a etapa de uma task nova (usada pelo `Default` da `Task`).
    #[default]
    Especificar,
    Planejar,
    Implementar,
    Revisar,
    Qa,
    Concluida,
}

impl Etapa {
    /// Todas, na ordem do fluxo.
    pub const TODAS: [Etapa; 6] = [
        Etapa::Especificar,
        Etapa::Planejar,
        Etapa::Implementar,
        Etapa::Revisar,
        Etapa::Qa,
        Etapa::Concluida,
    ];

    /// Posição da etapa em `TODAS` (0 a 5).
    pub fn indice(self) -> usize {
        Self::TODAS.iter().position(|e| *e == self).unwrap_or(0)
    }

    /// Nome para mostrar ao dev.
    pub fn nome(self) -> &'static str {
        match self {
            Etapa::Especificar => "Especificar",
            Etapa::Planejar => "Planejar",
            Etapa::Implementar => "Implementar",
            Etapa::Revisar => "Revisar",
            Etapa::Qa => "QA",
            Etapa::Concluida => "Concluída",
        }
    }
}

/// De que sistema veio uma task.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OrigemExterna {
    Jira,
    Github,
}

/// A task nasceu de uma task do Jira ou de uma issue do GitHub.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct VinculoExterno {
    pub origem: OrigemExterna,
    /// `ABC-123` ou `#42`.
    pub chave: String,
    pub url: String,
}

/// Estado de uma task. O texto da spec fica à parte, em `spec.md`, porque é o
/// dev quem escreve e edita: aqui só o que o app controla.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Task {
    /// `NNN-slug`, ex.: `003-login-com-google`. É também o nome da pasta.
    pub id: String,
    pub titulo: String,
    /// Data e hora em RFC 3339 (ex.: `2026-12-20T10:31:00-03:00`).
    pub criada_em: String,
    pub etapa: Etapa,
    /// O dev aprovou o plano (gate humano da etapa Planejar).
    pub plano_aprovado: bool,
    /// Quando o código foi alterado por último por um agente.
    /// Serve para saber se o QA e a revisão ficaram velhos.
    pub codigo_alterado_em: Option<String>,
    /// Último resultado do comando de teste do projeto.
    pub verificacao: Option<Verificacao>,
    /// O que o Desenvolvedor relatou na última implementação ou correção.
    pub implementacao: Option<RelatoImplementacao>,
    /// Rodadas de code review, da primeira à última.
    pub revisoes: Vec<Revisao>,
    /// Rodadas de QA, da primeira à última.
    pub qa: Vec<RodadaQa>,
    /// Sugestão de um agente esperando o dev aplicar ou descartar.
    pub proposta: Option<Proposta>,
    /// Resumo de cada execução de IA: custo, tokens, duração.
    pub execucoes: Vec<Execucao>,
    /// Linha do tempo legível: avanços, gates pulados, decisões.
    pub historico: Vec<Evento>,
    /// Os outros projetos desta task (o principal é o que tem a `.memoria`).
    pub projetos: Vec<ProjetoDaTask>,
    /// A task do Jira ou a issue do GitHub de onde esta task nasceu.
    pub origem: Option<VinculoExterno>,
    /// O que ficou para depois sem travar a task (P1, P2…).
    pub pendencias: Vec<Pendencia>,
    /// Suas intervenções no meio da task (N1, N2…): vão no prompt de todos.
    pub notas: Vec<Nota>,
    /// O que os agentes perguntaram a você sobre o escopo (Q1, Q2…).
    pub perguntas: Vec<Pergunta>,
    /// O que o Entrevistador entendeu da task, para você conferir.
    pub entendimento: String,
    /// Os scripts que você pediu no fim da task (veja `scripts_da_task.rs`).
    pub scripts: Vec<ScriptDaTask>,
    /// Um ajuste de poucas linhas: spec curta e sem a etapa Planejar.
    pub pequena: bool,
    /// O tipo da spec: muda o modelo dela e o que o Especificador cobra.
    pub tipo: TipoDaTask,
    /// O teto de gasto que você liberou só para esta task (senão, vale o do projeto).
    pub teto_usd: Option<f64>,
    /// A execução que parou no meio, para a próxima continuar de onde ela ficou.
    pub interrompida: Option<Interrompida>,
    /// A task (id) que precisa terminar antes desta ir para o código.
    pub depende_de: Option<String>,
    /// Há tasks que nasceram desta e esperam por ela.
    pub dividida: bool,
    /// As cópias do código só desta task (veja `copia.rs`). Vazio = a pasta de sempre.
    pub copias: Vec<CopiaDoCodigo>,
    /// O que o QA do time devolveu depois de testar a entrega (RJ1, RJ2…).
    pub rejects: Vec<Reject>,
    /// As categorias que você deu a ela (veja `tags.rs`).
    pub tags: Vec<String>,
    /// Como cada agente chegou à solução, da primeira execução à última.
    pub raciocinios: Vec<Raciocinio>,
}

/// O tipo da task: cada um tem o seu modelo de spec (`modelos/spec-<tipo>.md`).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TipoDaTask {
    #[default]
    Geral,
    Bug,
    Tela,
    Endpoint,
    Refatoracao,
}

impl TipoDaTask {
    /// As seções a mais da spec deste tipo (com as dicas), ou `""`.
    pub fn secoes(self) -> &'static str {
        match self {
            TipoDaTask::Geral => "",
            TipoDaTask::Bug => include_str!("../../modelos/spec-bug.md"),
            TipoDaTask::Tela => include_str!("../../modelos/spec-tela.md"),
            TipoDaTask::Endpoint => include_str!("../../modelos/spec-endpoint.md"),
            TipoDaTask::Refatoracao => include_str!("../../modelos/spec-refatoracao.md"),
        }
    }

    /// O que cobrar de uma spec deste tipo (vai no pedido ao Especificador).
    pub fn pedido(self) -> &'static str {
        match self {
            TipoDaTask::Geral => "",
            TipoDaTask::Bug => "É a correção de um bug. Um critério é o próprio defeito: com os passos de \"Como reproduzir\", o resultado agora é o esperado. Outro cobre o que funcionava ao redor e tem que continuar funcionando.",
            TipoDaTask::Tela => "É uma tela. Cada estado dela (carregando, vazio, com dados, erro, sem permissão) tem um critério, e a prova é `[tela]` ou `[playwright]`.",
            TipoDaTask::Endpoint => "É um endpoint. Há um critério para o sucesso (status e corpo) e um para cada erro da seção \"Erros\", e a prova é `[http]`.",
            TipoDaTask::Refatoracao => "É uma refatoração: quem usa não pode notar. Os critérios são os comportamentos que têm que continuar iguais, com a prova `[comando]` quando já há teste. Não invente comportamento novo.",
        }
    }

    pub fn nome(self) -> &'static str {
        match self {
            TipoDaTask::Geral => "geral",
            TipoDaTask::Bug => "bug",
            TipoDaTask::Tela => "tela",
            TipoDaTask::Endpoint => "endpoint",
            TipoDaTask::Refatoracao => "refatoração",
        }
    }
}

/// O que se sabe de uma execução que não terminou (você parou, ou ela caiu).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Interrompida {
    /// `Acao::id` da que parou.
    pub acao: String,
    pub em: String,
    pub motivo: String,
    /// Os últimos passos que ela mostrou.
    pub passos: Vec<String>,
    /// Os arquivos que ela já tinha mudado.
    pub arquivos: Vec<String>,
}

/// O código de um projeto da task numa pasta só dela (um `git worktree`).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct CopiaDoCodigo {
    /// A pasta do projeto, como ela está na task.
    pub projeto: String,
    /// A mesma pasta, dentro da cópia.
    pub pasta: String,
    /// A raiz da cópia (o projeto pode ser uma subpasta do repositório).
    pub raiz: String,
    pub branch: String,
}

/// Um outro projeto que a task também altera (veja `multiprojeto.rs`).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ProjetoDaTask {
    /// Caminho da pasta do projeto.
    pub pasta: String,
    /// O que ele é nesta task (ex.: "API do backend"): vai para o prompt.
    pub papel: String,
}

/// Resumo de uma execução de IA, para o custo da task.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Execucao {
    pub papel: Papel,
    /// Com que ferramenta rodou (execuções antigas: Claude Code).
    #[serde(default)]
    pub ferramenta: Ferramenta,
    /// A ação que rodou (`implementar`, `corrigir_revisao`…).
    pub acao: String,
    pub em: String,
    pub modelo: String,
    pub ok: bool,
    pub custo_usd: f64,
    pub tokens_entrada: u64,
    pub tokens_saida: u64,
    pub duracao_ms: u64,
    #[serde(default)]
    pub erro: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Evento {
    pub em: String,
    pub texto: String,
}

impl Task {
    /// As etapas desta task, na ordem.
    fn etapas(&self) -> impl DoubleEndedIterator<Item = Etapa> + '_ {
        Etapa::TODAS.into_iter().filter(|e| !(self.pequena && *e == Etapa::Planejar))
    }

    /// A etapa seguinte, ou `None` se já é a última.
    pub fn proxima_etapa(&self) -> Option<Etapa> {
        self.etapas().find(|e| *e > self.etapa)
    }

    /// A etapa anterior, ou `None` se já é a primeira.
    pub fn etapa_anterior(&self) -> Option<Etapa> {
        self.etapas().rev().find(|e| *e < self.etapa)
    }

    /// Acrescenta uma linha ao histórico, com a hora de agora.
    pub fn registrar(&mut self, texto: impl Into<String>) {
        self.historico.push(Evento { em: agora(), texto: texto.into() });
    }

    /// Cria uma pendência e devolve o id (`P<n>`).
    pub fn nova_pendencia(&mut self, tipo: TipoPendencia, texto: &str, refere: &str) -> String {
        let id = format!("P{}", proximo_numero("P", self.pendencias.iter().map(|p| p.id.as_str())));
        self.pendencias.push(Pendencia {
            id: id.clone(),
            tipo,
            texto: texto.trim().to_string(),
            refere: refere.to_string(),
            etapa: self.etapa,
            criada_em: agora(),
            ..Default::default()
        });
        id
    }

    /// Encerra as pendências abertas que seguram `refere` (o item foi decidido de outro jeito).
    pub fn encerrar_pendencias(&mut self, refere: &str, motivo: &str) {
        for p in self.pendencias.iter_mut().filter(|p| p.aberta() && p.refere == refere) {
            p.resolvida_em = Some(agora());
            p.resolucao = motivo.to_string();
        }
    }

    /// A linha de um critério no último QA.
    pub fn ultimo_resultado(&mut self, criterio_id: &str) -> Option<&mut ResultadoCriterio> {
        self.qa.last_mut()?.resultados.iter_mut().find(|r| r.id == criterio_id)
    }

    /// Um achado da última revisão.
    pub fn ultimo_achado(&mut self, achado_id: &str) -> Option<&mut Achado> {
        self.revisoes.last_mut()?.achados.iter_mut().find(|a| a.id == achado_id)
    }

    /// Abre a próxima rodada do QA e devolve o número dela.
    pub fn abrir_rodada(&mut self, em: String, resultados: Vec<ResultadoCriterio>) -> u32 {
        let rodada = self.qa.len() as u32 + 1;
        self.qa.push(RodadaQa { rodada, em, resultados });
        rodada
    }

    /// Os rejects deste critério que ainda valem: ele não passou (nem você o ajustou)
    /// depois que o reject chegou.
    pub fn rejects_abertos(&self, criterio_id: &str) -> Vec<&Reject> {
        let passou_depois = |r: &Reject| self.qa.iter().filter(|q| q.rodada >= r.rodada).flat_map(|q| &q.resultados).any(|x| x.id == r.criterio && !x.precisa_correcao());
        self.rejects.iter().filter(|r| r.criterio == criterio_id && !passou_depois(r)).collect()
    }

    /// Esta rodada foi aberta por um reject? Então ela não é um teste: é a anterior, com
    /// o critério rejeitado.
    pub fn rodada_de_reject(&self, rodada: u32) -> bool {
        self.rejects.iter().any(|r| r.rodada == rodada)
    }

    /// Quantas perguntas dos agentes esperam a sua resposta.
    pub fn perguntas_abertas(&self) -> usize {
        self.perguntas.iter().filter(|p| p.aberta()).count()
    }

    /// Guarda uma pergunta de um agente. Repetida (mesmo texto, já respondida ou
    /// não) ou vazia não entra. Devolve se entrou.
    pub fn nova_pergunta(&mut self, papel: Papel, texto: &str, motivo: &str, opcoes: Vec<String>) -> bool {
        // Uma linha só: a pergunta também vai para uma linha da spec.
        let texto = texto.split_whitespace().collect::<Vec<_>>().join(" ");
        let chave = crate::spec::normalizar(&texto);
        if texto.is_empty() || self.perguntas.iter().any(|p| crate::spec::normalizar(&p.texto) == chave) {
            return false;
        }
        self.perguntas.push(Pergunta {
            id: format!("Q{}", proximo_numero("Q", self.perguntas.iter().map(|p| p.id.as_str()))),
            papel,
            etapa: self.etapa,
            texto,
            motivo: motivo.trim().to_string(),
            opcoes: opcoes.into_iter().map(|o| o.trim().to_string()).filter(|o| !o.is_empty()).collect(),
            situacao: SituacaoPergunta::Aberta,
            resposta: String::new(),
            criada_em: agora(),
            respondida_em: None,
        });
        true
    }

    /// Soma do custo de todas as execuções, em dólares.
    pub fn custo_total(&self) -> f64 {
        self.execucoes.iter().map(|e| e.custo_usd).sum()
    }

    /// Alguma execução foi por uma ferramenta que não diz quanto custou (o Copilot)? Então
    /// `custo_total` é só uma parte.
    pub fn custo_incompleto(&self) -> bool {
        self.execucoes.iter().any(|e| e.ferramenta != Ferramenta::ClaudeCode && e.custo_usd == 0.0)
    }

    /// Soma dos tokens (entrada + saída) de todas as execuções.
    pub fn tokens_total(&self) -> u64 {
        self.execucoes.iter().map(|e| e.tokens_entrada + e.tokens_saida).sum()
    }
}

/// O número depois do maior que já existe: a lista pode ter buracos (uma etapa
/// reiniciada tira as perguntas dela), e um id não se repete.
fn proximo_numero<'a>(letra: &str, ids: impl Iterator<Item = &'a str>) -> u32 {
    ids.filter_map(|id| id.strip_prefix(letra)?.parse::<u32>().ok()).max().unwrap_or(0) + 1
}
