//! Os tipos de dados do app: o que fica gravado em `.memoria/` e o que vai para o front.
//!
//! Só dados aqui, sem E/S e quase sem lógica. Cada `struct` deriva:
//! - `Serialize`/`Deserialize` (serde): vira JSON no disco e na ponte com o front;
//! - `Clone`: para copiar quando preciso (são dados pequenos);
//! - `Debug`: para `{:?}` em logs e testes.
//!
//! O espelho destes tipos no TypeScript fica em `src/tipos.ts`. Mudou um campo
//! aqui? Mude lá também.
//!
//! `#[serde(default)]` em uma struct faz o campo que falta no JSON ganhar o valor
//! de `Default`. É o que deixa um `estado.json` antigo continuar abrindo depois
//! que um campo novo é criado.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Etapas do fluxo
// ---------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// A equipe (agentes de IA)
// ---------------------------------------------------------------------------

/// O papel de cada agente de IA. O perfil completo (skill, ferramentas,
/// schema da resposta) fica em `equipe.rs`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Papel {
    /// Antes da spec: pergunta o que falta decidir no escopo.
    Entrevistador,
    Especificador,
    Planejador,
    Desenvolvedor,
    Revisor,
    Qa,
    Arquivista,
    /// No fim da task: escreve os scripts que você pedir (scripts_da_task.rs).
    Roteirista,
    /// Fora das tasks: prepara o projeto para a IA (analises.rs).
    Harness,
    /// Fora das tasks: mapeia fluxos e regras de negócio (analises.rs).
    Analista,
}

/// A ferramenta de IA que um agente usa (veja `ferramentas.rs`).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Ferramenta {
    /// Claude Code CLI (`claude -p`): resposta por JSON Schema, custo, bloqueios no CLI e ambiente.
    #[default]
    ClaudeCode,
    /// GitHub Copilot CLI (`copilot -p`): roda no terminal, sem custo nem schema.
    CopilotCli,
    /// Chat do GitHub Copilot no VS Code (modo agente): você acompanha e aprova lá.
    CopilotVscode,
}

impl Ferramenta {
    /// O nome para mostrar.
    pub fn nome(self) -> &'static str {
        match self {
            Ferramenta::ClaudeCode => "Claude Code",
            Ferramenta::CopilotCli => "Copilot CLI",
            Ferramenta::CopilotVscode => "Copilot VS Code",
        }
    }
}

/// O que o dev pode ajustar em cada agente, por projeto.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct ConfigAgente {
    /// Com que ferramenta ele trabalha.
    pub ferramenta: Ferramenta,
    /// Modelo: `haiku`, `sonnet`, `opus` ou um id completo (depende da ferramenta;
    /// no chat do VS Code vale o que estiver escolhido lá).
    pub modelo: String,
    /// Esforço de raciocínio (`low`, `medium`, `high`). Vazio = padrão do CLI.
    pub esforco: String,
    /// A "constituição do agente": artigos que só ele cumpre (DEV1, QA1…).
    /// Valem depois da Constituição do projeto e antes da skill.
    pub artigos: Vec<String>,
    /// Ids dos conceitos da biblioteca pessoal que ele aplica (TDD, AAA…).
    pub conceitos: Vec<String>,
    /// Outro modelo só para uma ação dele (`corrigir_verificacao` → haiku). A chave é
    /// `Acao::id`; o que não está aqui usa o `modelo` e o `esforco` de cima.
    pub por_acao: BTreeMap<String, ModeloDaAcao>,
}

/// O modelo de uma ação só. Campo vazio = o do agente.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ModeloDaAcao {
    pub modelo: String,
    pub esforco: String,
}

impl ConfigAgente {
    /// O modelo e o esforço que valem para uma ação.
    pub fn para_a_acao(&self, acao: &str) -> (String, String) {
        let dela = self.por_acao.get(acao);
        let ou = |proprio: Option<&String>, geral: &String| proprio.map(|p| p.trim()).filter(|p| !p.is_empty()).unwrap_or(geral).to_string();
        (ou(dela.map(|d| &d.modelo), &self.modelo), ou(dela.map(|d| &d.esforco), &self.esforco))
    }
}

impl Default for ConfigAgente {
    fn default() -> Self {
        Self {
            ferramenta: Ferramenta::ClaudeCode,
            modelo: "sonnet".into(),
            esforco: String::new(),
            artigos: Vec::new(),
            conceitos: Vec::new(),
            por_acao: BTreeMap::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// Configuração do projeto (.memoria/projeto.json)
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct ConfigProjeto {
    /// Versão do formato, para migrações futuras.
    pub versao: u32,
    /// Comando que prova que o código está são (gate da etapa Implementar).
    /// Ex.: `cargo test`, `npm test`. Vazio = sem verificação automática.
    pub comando_teste: String,
    /// Lint, tipos, formatação…: rodam junto do comando de teste, e o gate cobra todos.
    pub checagens: Vec<ChecagemDoProjeto>,
    /// O arquivo OpenAPI do projeto (`docs/openapi.yaml`): o gate mostra o que a task
    /// quebrou no contrato. Vazio = não confere.
    pub contrato_api: String,
    /// Quanto cada task pode gastar, em dólares, antes de o app parar e perguntar a
    /// você. 0 = sem teto.
    pub teto_usd: f64,
    /// Quantas vezes tentar de novo sozinho quando a rede cai ou o limite de uso acaba.
    pub tentativas: u32,
    /// O que rodar numa cópia nova do código (`npm ci`): ela vem sem o que o Git ignora.
    pub comando_copia: String,
    /// Branch de onde a task saiu: o diff do Revisor é contra ela.
    pub branch_base: String,
    /// Nota mínima (0 a 10) do Revisor para passar no gate.
    pub nota_minima: f64,
    /// Máximo de caracteres do diff mandados ao Revisor (economia de tokens).
    pub limite_diff: usize,
    /// Caminho do executável `claude`, se não estiver no PATH.
    pub executavel_claude: String,
    /// Caminho do executável `copilot` (GitHub Copilot CLI), se não estiver no PATH.
    pub executavel_copilot: String,
    /// De onde vêm as tasks deste projeto (Jira, GitHub). Veja `integracoes.rs`.
    pub fontes: FontesDoProjeto,
    /// Como o QA testa com o projeto rodando (opcional; veja `rodando.rs`).
    pub qa_rodando: QaRodando,
    /// Ajustes por agente. O que faltar usa o padrão de `equipe.rs`.
    pub equipe: BTreeMap<Papel, ConfigAgente>,
}

impl Default for ConfigProjeto {
    fn default() -> Self {
        Self {
            versao: 1,
            comando_teste: String::new(),
            checagens: Vec::new(),
            contrato_api: String::new(),
            teto_usd: 0.0,
            tentativas: 2,
            comando_copia: String::new(),
            branch_base: "main".into(),
            nota_minima: 7.0,
            limite_diff: 60_000,
            executavel_claude: String::new(),
            executavel_copilot: String::new(),
            fontes: FontesDoProjeto::default(),
            qa_rodando: QaRodando::default(),
            equipe: BTreeMap::new(),
        }
    }
}

/// Uma checagem do projeto além dos testes (`npx tsc --noEmit`, `cargo clippy`…).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ChecagemDoProjeto {
    /// Como ela aparece no gate: "Tipos", "Lint".
    pub nome: String,
    pub comando: String,
}

impl ConfigProjeto {
    /// O que prova o código, na ordem em que roda: as checagens (que são rápidas) e, por
    /// último, os testes. Só o que tem comando.
    pub fn provas(&self) -> Vec<ChecagemDoProjeto> {
        let testes = ChecagemDoProjeto { nome: "Testes".into(), comando: self.comando_teste.clone() };
        let com_nome = |c: &ChecagemDoProjeto| ChecagemDoProjeto { nome: if c.nome.trim().is_empty() { c.comando.trim().to_string() } else { c.nome.trim().to_string() }, comando: c.comando.trim().to_string() };
        self.checagens.iter().chain([&testes]).filter(|c| !c.comando.trim().is_empty()).map(com_nome).collect()
    }
}

/// O QA com o projeto no ar: o app sobe o projeto antes do QA (e derruba
/// depois) e, se pedido, dá ao QA um navegador (Playwright MCP).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct QaRodando {
    /// Comando que sobe o projeto (ex.: `npm run dev`). Vazio = o app não sobe nada.
    pub comando: String,
    /// Endereço que responde quando o projeto está no ar (ex.: `http://localhost:5173`).
    pub url: String,
    /// Dar ao QA um navegador (Playwright MCP; no chat do VS Code, o que ele tiver).
    pub navegador: bool,
    /// Mostrar a janela do navegador enquanto o QA testa (senão, invisível).
    pub navegador_visivel: bool,
    /// Quanto esperar o projeto responder, em segundos.
    pub espera_segundos: u64,
}

impl Default for QaRodando {
    fn default() -> Self {
        Self { comando: String::new(), url: String::new(), navegador: false, navegador_visivel: false, espera_segundos: 90 }
    }
}

/// O quadro/JQL do Jira e o repositório do GitHub de onde vêm as tasks do projeto.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct FontesDoProjeto {
    /// Id do quadro (board) do Jira. Vazio = usar só a JQL.
    pub jira_quadro: String,
    /// JQL (filtro). Ex.: `project = ABC AND assignee = currentUser()`.
    pub jira_jql: String,
    /// `dono/repositorio` no GitHub.
    pub github_repositorio: String,
    /// Busca do GitHub. Ex.: `is:open assignee:@me`.
    pub github_filtro: String,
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

// ---------------------------------------------------------------------------
// A task (.memoria/tasks/<id>/estado.json)
// ---------------------------------------------------------------------------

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
            TipoDaTask::Bug => include_str!("../modelos/spec-bug.md"),
            TipoDaTask::Tela => include_str!("../modelos/spec-tela.md"),
            TipoDaTask::Endpoint => include_str!("../modelos/spec-endpoint.md"),
            TipoDaTask::Refatoracao => include_str!("../modelos/spec-refatoracao.md"),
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
}

/// Um script que o Roteirista escreveu a seu pedido, e que só você roda.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ScriptDaTask {
    /// `inserir-config-da-tela`: é também o nome do arquivo.
    pub nome: String,
    pub titulo: String,
    /// O que ele muda e onde.
    pub descricao: String,
    /// `inserir-config-da-tela.mjs`, em `.memoria/tasks/<id>/scripts/`.
    pub arquivo: String,
    pub argumentos: Vec<ArgumentoScript>,
    /// Os nomes das variáveis de ambiente que ele lê.
    pub variaveis: Vec<String>,
    /// O que saber antes de rodar.
    pub observacao: String,
    /// Sabe mostrar o que faria, sem mudar nada?
    pub simula: bool,
    /// Por que ele não roda (erro de sintaxe, argumento inválido). Vazio = está certo.
    pub problema: String,
    pub criado_em: String,
    pub ultima: Option<ExecucaoScript>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TipoArgumento {
    #[default]
    Texto,
    Numero,
    /// `true` ou `false`.
    SimNao,
    Escolha,
}

/// Um campo do formulário de um script.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ArgumentoScript {
    pub nome: String,
    pub descricao: String,
    pub tipo: TipoArgumento,
    pub opcoes: Vec<String>,
    pub padrao: String,
    pub obrigatorio: bool,
}

/// O que aconteceu na última vez que você rodou (ou simulou) um script.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ExecucaoScript {
    pub em: String,
    pub simulacao: bool,
    /// Os argumentos que você passou.
    pub valores: BTreeMap<String, String>,
    pub ok: bool,
    /// Você parou no meio.
    pub parada: bool,
    pub codigo_saida: Option<i32>,
    /// Final da saída, com os segredos mascarados.
    pub saida: String,
    pub duracao_ms: u64,
}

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

/// O campo `raciocinio` da resposta dos agentes das etapas (regra 7 de `_regras.md`).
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

/// Um outro projeto que a task também altera (veja `multiprojeto.rs`).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ProjetoDaTask {
    /// Caminho da pasta do projeto.
    pub pasta: String,
    /// O que ele é nesta task (ex.: "API do backend"): vai para o prompt.
    pub papel: String,
}

/// Resultado de rodar o `comando_teste` do projeto.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Verificacao {
    pub comando: String,
    pub ok: bool,
    pub codigo_saida: Option<i32>,
    /// Final da saída (stdout + stderr), cortado para não pesar.
    pub saida: String,
    pub em: String,
    pub duracao_ms: u64,
    /// Cada comando que rodou, quando foi mais de um (testes, lint, tipos…).
    pub partes: Vec<ParteDaVerificacao>,
}

/// Um dos comandos de uma verificação.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ParteDaVerificacao {
    /// "Tipos", "Lint"… (com mais de um projeto, o nome dele vem na frente).
    pub nome: String,
    pub comando: String,
    pub ok: bool,
    pub codigo_saida: Option<i32>,
    pub duracao_ms: u64,
}

/// O que o Desenvolvedor disse que fez.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct RelatoImplementacao {
    pub resumo: String,
    pub arquivos_alterados: Vec<String>,
    pub testes_rodados: String,
    pub pendencias: Vec<String>,
    /// `true` quando foi uma correção (de verificação, revisão ou QA).
    pub correcao: bool,
    pub em: String,
}

// --- Code review -----------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Severidade {
    /// Bug, critério de aceite violado ou regra do projeto quebrada.
    Bloqueia,
    /// Deveria ser corrigido, mas não impede o merge sozinho.
    Importante,
    /// Melhoria opcional.
    Sugestao,
}

/// O que o dev decidiu sobre um achado do Revisor.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum DecisaoAchado {
    /// Ainda não decidiu.
    #[default]
    Pendente,
    /// Vai corrigir: entra no "Corrigir aceitos".
    Aceito,
    /// Falso positivo ou não vale a pena (com motivo).
    Descartado,
    /// Você mesmo corrigiu: não precisa do Desenvolvedor nem trava o gate.
    Corrigido,
    /// Depende de outra coisa (outro time, mudança de negócio): virou uma
    /// pendência da task e não trava o gate. Veja `Pendencia`.
    Adiado,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Achado {
    /// `R<rodada>-<n>`, ex.: `R1-03`.
    pub id: String,
    pub severidade: Severidade,
    pub arquivo: String,
    pub linha: Option<u32>,
    pub problema: String,
    /// Cenário concreto em que o problema acontece. Achado sem cenário não entra.
    pub cenario: String,
    pub sugestao: String,
    /// Regra do CLAUDE.md, decisão da `.memoria` ou critério (CA-xx) que fere.
    pub regra: String,
    /// A classe do erro (`entrada-sem-validacao`), a mesma em todas as tasks; vazio
    /// se ele só existe nesta. Veja `erros_repetidos.rs`.
    #[serde(default)]
    pub tipo: String,
    /// A regra geral que teria evitado o erro.
    #[serde(default)]
    pub licao: String,
    #[serde(default)]
    pub decisao: DecisaoAchado,
    #[serde(default)]
    pub motivo_descarte: String,
    /// Sua dica para a correção ("use o validador que já existe em X"). Vai
    /// junto com o achado para o Desenvolvedor.
    #[serde(default)]
    pub orientacao: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Revisao {
    pub rodada: u32,
    pub em: String,
    /// 0 a 10.
    pub nota: f64,
    pub resumo: String,
    pub achados: Vec<Achado>,
}

// --- QA --------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StatusCriterio {
    Passou,
    Falhou,
    #[default]
    NaoTestado,
}

/// Uma linha da tabela de evidências: um critério de aceite em uma rodada.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct ResultadoCriterio {
    /// `CA-01`…
    pub id: String,
    /// Texto do critério no momento do teste.
    pub criterio: String,
    pub status: StatusCriterio,
    /// Como foi testado: o comando, o teste automatizado ou o passo manual.
    pub como: String,
    /// A prova: trecho da saída, nome do teste que passou, arquivo:linha.
    pub evidencia: String,
    /// O script de teste que decidiu o resultado (`ca-01.mjs`, em
    /// `.memoria/tasks/<id>/testes/`). Vazio = o QA testou de outro jeito.
    #[serde(default)]
    pub script: String,
    #[serde(default)]
    pub observacao: String,
    /// Sua dica para a correção deste critério (vai para o Desenvolvedor).
    #[serde(default)]
    pub orientacao: String,
    /// O seu ajuste no resultado do QA (conferido à mão, adiado).
    #[serde(default)]
    pub ajuste: AjusteCriterio,
    /// A evidência que você conferiu à mão, ou o motivo do adiamento.
    #[serde(default)]
    pub nota_ajuste: String,
    /// Como uma pessoa repete este teste (os passos, um por linha). Com `script`, basta
    /// rodar o comando dele, e isto vem vazio.
    #[serde(default)]
    pub como_rodar: String,
    /// Passou, mas com isto: o que quem recebe a entrega precisa saber.
    #[serde(default)]
    pub ressalva: String,
    /// Como a linha estava antes de você marcar (veja `fluxo::marcar_criterio`): é o que
    /// "Desfazer" devolve.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub antes_da_marca: Option<Box<ResultadoCriterio>>,
}

/// A sua marca num critério, na tabela do QA.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Marca {
    Passou,
    /// Passou, com uma ressalva: não trava o gate e segue na descrição do PR.
    Ressalva,
    NaoPassou,
    /// Tira a sua marca: volta o que valia antes dela.
    Nenhuma,
}

/// O que vai em "Como foi testado" no critério que você reprovou à mão.
pub const CONFERIDO_A_MAO: &str = "Conferido à mão";

/// O que você decidiu sobre um critério que o QA não aprovou.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AjusteCriterio {
    /// Vale o que o QA disse.
    #[default]
    Nenhum,
    /// Você conferiu e passou (a evidência fica em `nota_ajuste`).
    ConferidoAMao,
    /// Depende de outra coisa: virou pendência e não trava o gate.
    Adiado,
}

impl ResultadoCriterio {
    /// Ainda precisa de correção? (Reprovado e sem ajuste seu.)
    pub fn precisa_correcao(&self) -> bool {
        self.status != StatusCriterio::Passou && self.ajuste == AjusteCriterio::Nenhum
    }

    /// Passou no teste, ou você conferiu à mão.
    pub fn passou(&self) -> bool {
        match self.ajuste {
            AjusteCriterio::Nenhum => self.status == StatusCriterio::Passou,
            AjusteCriterio::ConferidoAMao => true,
            AjusteCriterio::Adiado => false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct RodadaQa {
    pub rodada: u32,
    pub em: String,
    pub resultados: Vec<ResultadoCriterio>,
}

/// O que vai em "Como foi testado" no critério que o QA do time rejeitou.
pub const REJEITADO: &str = "Rejeitado pelo QA";

/// Um reject: o QA do time testou a entrega e devolveu. O critério que ele derruba volta
/// a reprovar, com o relato como evidência (veja `fluxo::registrar_reject`).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Reject {
    /// `RJ1`, `RJ2`…
    pub id: String,
    pub em: String,
    /// O que o QA encontrou.
    pub texto: String,
    /// O critério que ele derrubou (`CA-02`).
    pub criterio: String,
    /// A rodada de QA em que ele entrou.
    pub rodada: u32,
}

// --- Propostas e memória ---------------------------------------------------

/// Uma sugestão de agente que só vale depois que o dev aplica.
///
/// `#[serde(tag = "tipo")]` grava o enum como `{"tipo": "spec", "texto": ...}`:
/// o campo `tipo` diz qual variante é. No TypeScript isso vira uma "union
/// discriminada" (veja `Proposta` em `src/tipos.ts`).
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum Proposta {
    /// Nova versão inteira do `spec.md`.
    Spec { texto: String, mudancas: Vec<String> },
    /// Conteúdo da seção `## Plano` do `spec.md`.
    Plano { texto: String },
    /// Itens para gravar na memória do projeto (só na etapa Concluída).
    Memoria { itens: Vec<ItemMemoria> },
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

// --- Registro ----------------------------------------------------------------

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

/// Data e hora local agora, em RFC 3339. Todas as datas do app saem daqui,
/// então comparar duas como texto (`a > b`) dá a ordem certa.
pub fn agora() -> String {
    chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}

/// O número depois do maior que já existe: a lista pode ter buracos (uma etapa
/// reiniciada tira as perguntas dela), e um id não se repete.
fn proximo_numero<'a>(letra: &str, ids: impl Iterator<Item = &'a str>) -> u32 {
    ids.filter_map(|id| id.strip_prefix(letra)?.parse::<u32>().ok()).max().unwrap_or(0) + 1
}

impl Task {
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

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn etapas_andam_nos_dois_sentidos() {
        let vizinhas = |etapa, pequena| {
            let t = Task { etapa, pequena, ..Default::default() };
            (t.etapa_anterior(), t.proxima_etapa())
        };
        assert_eq!(vizinhas(Etapa::Especificar, false), (None, Some(Etapa::Planejar)));
        assert_eq!(vizinhas(Etapa::Implementar, false), (Some(Etapa::Planejar), Some(Etapa::Revisar)));
        assert_eq!(vizinhas(Etapa::Concluida, false), (Some(Etapa::Qa), None));
        // A pequena não tem Planejar.
        assert_eq!(vizinhas(Etapa::Especificar, true), (None, Some(Etapa::Implementar)));
        assert_eq!(vizinhas(Etapa::Implementar, true), (Some(Etapa::Especificar), Some(Etapa::Revisar)));
    }

    #[test]
    fn proposta_grava_com_o_campo_tipo() {
        let p = Proposta::Plano { texto: "x".into() };
        let json = serde_json::to_string(&p).unwrap();
        assert_eq!(json, r#"{"tipo":"plano","texto":"x"}"#);
    }

    #[test]
    fn task_antiga_sem_campos_novos_ainda_abre() {
        // Um estado.json mínimo: o resto vem do Default graças ao #[serde(default)].
        let t: Task = serde_json::from_str(r#"{"id":"001-a","titulo":"A"}"#).unwrap();
        assert_eq!(t.etapa, Etapa::Especificar);
        assert!(t.revisoes.is_empty());
        assert!(t.perguntas.is_empty() && t.rejects.is_empty() && t.tags.is_empty() && t.raciocinios.is_empty());
    }

    #[test]
    fn pergunta_repetida_ou_vazia_nao_entra() {
        let mut t = Task::default();
        assert!(t.nova_pergunta(Papel::Entrevistador, "Quem pode\n  aprovar?", "muda a permissão", vec!["Só o admin".into(), "  ".into()]));
        assert_eq!((t.perguntas[0].id.as_str(), t.perguntas[0].texto.as_str()), ("Q1", "Quem pode aprovar?"));
        assert_eq!(t.perguntas[0].opcoes, vec!["Só o admin"]);
        assert!(!t.nova_pergunta(Papel::Planejador, "quem pode aprovar?", "", vec![]), "a mesma pergunta, de outro agente");
        assert!(!t.nova_pergunta(Papel::Planejador, "  ", "", vec![]));
        assert!(t.nova_pergunta(Papel::Planejador, "E se falhar?", "", vec![]));
        assert_eq!(t.perguntas[1].id, "Q2");
        assert_eq!(t.perguntas_abertas(), 2);
    }
}
