//! A conversa entre você e os agentes: perguntas, propostas, o que eles pensaram, pendências e notas.

use serde::{Deserialize, Serialize};

use super::{Etapa, Papel};

/// Em que pé está uma pergunta de um agente.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SituacaoPergunta {
    /// Esperando você: trava o gate da etapa.
    #[default]
    Aberta,
    Respondida,
    /// Você deixou a escolha com o agente (ele decide e diz o que escolheu).
    Delegada,
}

/// Uma dúvida de escopo que um agente mandou para você em vez de supor. A
/// resposta vai para a spec (`## Perguntas em aberto`, como `[x]`) e para o
/// prompt de todos, acima do plano.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Pergunta {
    /// `Q1`, `Q2`…
    pub id: String,
    /// Quem perguntou.
    pub papel: Papel,
    /// Em que etapa.
    pub etapa: Etapa,
    pub texto: String,
    /// O que muda na entrega conforme a resposta.
    #[serde(default)]
    pub motivo: String,
    /// Respostas prontas para escolher (a recomendada primeiro). Pode ser vazia.
    #[serde(default)]
    pub opcoes: Vec<String>,
    #[serde(default)]
    pub situacao: SituacaoPergunta,
    #[serde(default)]
    pub resposta: String,
    pub criada_em: String,
    #[serde(default)]
    pub respondida_em: Option<String>,
}

impl Pergunta {
    pub fn aberta(&self) -> bool {
        self.situacao == SituacaoPergunta::Aberta
    }

    /// A resposta como aparece na spec e no prompt.
    pub fn resposta_escrita(&self) -> &str {
        match self.situacao {
            SituacaoPergunta::Delegada => "a critério do agente",
            _ => self.resposta.trim(),
        }
    }
}

/// A sua resposta a uma pergunta (o que a tela manda).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct RespostaPergunta {
    pub id: String,
    pub resposta: String,
    /// Deixar o agente decidir (aí `resposta` é ignorada).
    pub delegar: bool,
}

/// Como um agente chegou à solução, numa execução. É para você aprender com ela: não
/// vai no prompt de ninguém.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Raciocinio {
    pub em: String,
    pub papel: Papel,
    /// `planejar`, `corrigir_qa`… (veja `prompts::Acao::id`).
    pub acao: String,
    /// A etapa em que a task estava: é nela que ele aparece.
    pub etapa: Etapa,
    #[serde(flatten)]
    pub explicacao: Explicacao,
}

/// O campo `explicacao` da resposta dos agentes das etapas (regra 7 de `_estudo.md`).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Explicacao {
    /// Para você pensar antes de ver o resto.
    pub pergunta: String,
    pub problema: String,
    /// Os passos, na ordem em que ele pensou.
    pub caminho: Vec<String>,
    pub alternativas: Vec<Alternativa>,
    pub solucao: String,
    pub estudar: Vec<ParaEstudar>,
}

/// O que o agente considerou e deixou de lado.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Alternativa {
    pub opcao: String,
    pub por_que_nao: String,
}

/// Um conceito por trás da decisão e onde ele aparece nesta task.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ParaEstudar {
    pub conceito: String,
    pub onde: String,
}

/// De onde vem uma pendência.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TipoPendencia {
    /// Depende de algo de fora: outro time, outro sistema, ambiente, acesso.
    #[default]
    Externa,
    /// Depende de uma decisão de negócio que ainda não veio.
    Negocio,
}

/// Algo que ficou para depois sem travar a próxima etapa. Fica à vista no
/// cabeçalho, vai no prompt (para ninguém "consertar" o que depende de fora) e
/// na descrição do PR. Quando resolve, o item volta a valer.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Pendencia {
    /// `P1`, `P2`…
    pub id: String,
    pub tipo: TipoPendencia,
    /// O que falta e de quem depende.
    pub texto: String,
    /// O que ela deixa de travar: um achado (`R1-03`), um critério (`CA-02`)
    /// ou uma checagem do gate (`gate:<descrição>`). Vazio = só um registro.
    pub refere: String,
    /// Em que etapa foi criada. Uma checagem do gate só deixa de travar nessa etapa;
    /// a dos testes do projeto, até o QA.
    pub etapa: Etapa,
    pub criada_em: String,
    pub resolvida_em: Option<String>,
    pub resolucao: String,
}

impl Pendencia {
    pub fn aberta(&self) -> bool {
        self.resolvida_em.is_none()
    }
}

/// Uma intervenção sua no meio da task: mudança de rumo ou de negócio. As
/// ativas vão no prompt de todo agente, acima do plano.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Nota {
    /// `N1`, `N2`…
    pub id: String,
    pub em: String,
    pub etapa: Etapa,
    pub texto: String,
    /// Também foi escrita na spec (seção "Mudanças durante a task")?
    pub na_spec: bool,
    pub ativa: bool,
}

/// Uma sugestão de agente que só vale depois que o dev aplica.
///
/// `#[serde(tag = "tipo")]` grava o enum como `{"tipo": "spec", "texto": ...}`:
/// o campo `tipo` diz qual variante é. No TypeScript isso vira uma "union
/// discriminada" (veja `Proposta` em `src/tipos/`).
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum Proposta {
    /// Nova versão inteira do `spec.md`.
    Spec { texto: String, mudancas: Vec<String> },
    /// Conteúdo da seção `## Plano` do `spec.md`.
    Plano { texto: String },
    /// A task em dia com o código que a branch já tem.
    Progresso(ProgressoDaBranch),
    /// Itens para gravar na memória do projeto (só na etapa Concluída).
    Memoria { itens: Vec<ItemMemoria> },
}

/// O que o Conferente leu no diff, numa execução só: a spec, o plano e quanto de cada
/// critério já está no código.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ProgressoDaBranch {
    /// O `spec.md` inteiro, já com o `## Plano`.
    pub texto: String,
    pub mudancas: Vec<String>,
    /// O que o código já faz.
    pub resumo: String,
    pub criterios: Vec<CriterioNoCodigo>,
}

/// Quanto de um critério de aceite já está no código. É leitura, não prova: quem prova
/// são os testes e o QA.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct CriterioNoCodigo {
    pub id: String,
    /// O texto do critério (o app preenche).
    pub criterio: String,
    pub situacao: SituacaoNoCodigo,
    /// Arquivo e função, ou linha.
    pub onde: String,
    /// O que falta, quando não está feito.
    pub falta: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SituacaoNoCodigo {
    Feito,
    Parcial,
    #[default]
    Falta,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TipoMemoria {
    /// Escolha de arquitetura ou de produto, com o porquê → `.memoria/decisoes.md`.
    Decisao,
    /// Fato útil para as próximas tasks (como rodar, armadilha) → `CLAUDE.md`.
    Aprendizado,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ItemMemoria {
    pub tipo: TipoMemoria,
    pub titulo: String,
    pub texto: String,
    #[serde(default)]
    pub motivo: String,
    /// Em que memória gravar: a pasta de um workspace ou de um projeto ligado a
    /// esta task. Vazio = onde a task mora.
    #[serde(default)]
    pub destino: String,
}
