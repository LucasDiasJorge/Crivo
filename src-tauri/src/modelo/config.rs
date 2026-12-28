//! Os Ajustes de um projeto: comandos, equipe, ferramentas de IA e fontes da Entrada.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// O papel de cada agente de IA. O perfil completo (skill, ferramentas,
/// schema da resposta) fica em `equipe.rs`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Papel {
    /// Antes da spec: pergunta o que falta decidir no escopo.
    Entrevistador,
    Especificador,
    Planejador,
    /// Quando já há código na branch: lê o diff e atualiza a task por ele (fluxo/progresso.rs).
    Conferente,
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
    pub fn para_a_acao(mut self, acao: &str) -> Self {
        if let Some(dela) = self.por_acao.remove(acao) {
            for (geral, proprio) in [(&mut self.modelo, dela.modelo), (&mut self.esforco, dela.esforco)] {
                if !proprio.trim().is_empty() {
                    *geral = proprio.trim().into();
                }
            }
        }
        self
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
        let mut provas = self.checagens_com_comando();
        if !self.comando_teste.trim().is_empty() {
            provas.push(ChecagemDoProjeto { nome: "Testes".into(), comando: self.comando_teste.trim().into() });
        }
        provas
    }

    /// As checagens que rodam junto dos testes; sem nome, vale o comando.
    pub fn checagens_com_comando(&self) -> Vec<ChecagemDoProjeto> {
        let limpa = |c: &ChecagemDoProjeto| {
            let (nome, comando) = (c.nome.trim(), c.comando.trim());
            ChecagemDoProjeto { nome: if nome.is_empty() { comando } else { nome }.into(), comando: comando.into() }
        };
        self.checagens.iter().filter(|c| !c.comando.trim().is_empty()).map(limpa).collect()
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
