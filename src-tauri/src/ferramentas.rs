//! As ferramentas de IA que um agente pode usar, e o que cada uma garante.
//!
//! | Ferramenta | Resposta | Custo | Bloqueios da Constituição | Ambiente |
//! |---|---|---|---|---|
//! | Claude Code | JSON Schema (`--json-schema`) | sim (só registro, sem teto) | no CLI + gate | sim |
//! | Copilot CLI | bloco ```json na última mensagem | não | Git e escrita (`--deny-tool`) + gate | sim |
//! | Copilot no VS Code | arquivo que o agente grava | não | só o gate | não |
//!
//! O que vale para todas, porque é do app e não da ferramenta: o prompt
//! (Constituição, skills, conceitos), a máscara de segredos no que volta, a
//! leitura da resposta (`saidas.rs`) e os gates.
//!
//! Para incluir outra ferramenta: uma variante em `modelo::Ferramenta`, um item
//! em `CATALOGO` e um braço em `executar`.

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use crate::andamento::Andamento;
use crate::constituicao::{self, Constituicao};
use crate::equipe::{self, Perfil};
use crate::erro::Resultado;
use crate::modelo::{ConfigAgente, ConfigProjeto, Ferramenta};
use crate::{claude, copilot};

/// O pedido de uma execução. `Pedido::novo` põe o que é de todas; quem chama, o resto.
#[derive(Clone)]
pub struct Pedido {
    pub pasta: PathBuf,
    /// Caminho do executável escolhido pelo dev (vazio = procurar no PATH).
    pub executavel: String,
    pub modelo: String,
    pub esforco: String,
    pub sistema: String,
    pub mensagem: String,
    pub ferramentas: Vec<String>,
    pub negar: Vec<String>,
    /// Pode editar arquivos sem pedir permissão?
    pub edita: bool,
    /// JSON Schema da resposta (uma linha).
    pub schema: String,
    /// Variáveis de ambiente do processo (do `.memoria/ambiente`). Os comandos que
    /// a IA roda no terminal as herdam; o prompt só leva os nomes.
    pub ambiente: Vec<(String, String)>,
    /// Outros projetos da task (`--add-dir`): a IA pode ler e editar neles também.
    pub diretorios_extras: Vec<PathBuf>,
    /// Servidores MCP só desta execução (JSON do `--mcp-config`), ex.: o
    /// navegador do QA. `None` = nenhum MCP do app (o padrão: menos tokens).
    pub mcp: Option<String>,
    /// Ferramentas a mais já liberadas (ex.: `mcp__playwright`).
    pub permitir_extra: Vec<String>,
}

impl Pedido {
    /// O mesmo pedido, só com o trabalho: sem a explicação para o dev e sem contar o andamento.
    pub fn sem_o_estudo(mut self) -> Self {
        let campo = equipe::CAMPO_DO_ESTUDO;
        self.sistema = self.sistema.replace(equipe::ESTUDO.trim(), "");
        let da_skill = |l: &&str| !["- `explicacao`:", "- `raciocinio`:"].iter().any(|c| l.starts_with(c));
        self.sistema = self.sistema.lines().filter(da_skill).collect::<Vec<_>>().join("\n");
        if let Ok(mut schema) = serde_json::from_str::<serde_json::Value>(&self.schema) {
            if let Some(campos) = schema["properties"].as_object_mut() {
                campos.remove(campo);
            }
            if let Some(obrigatorios) = schema["required"].as_array_mut() {
                obrigatorios.retain(|c| c != campo);
            }
            self.schema = schema.to_string();
        }
        self
    }

    /// O que toda execução tem: o perfil do agente, os ajustes dele e o que o CLI recusa
    /// (os comandos de Git proibidos e o que a Constituição protege).
    pub fn novo(perfil: &Perfil, ajustes: &ConfigAgente, config: &ConfigProjeto, pasta: &Path, constituicao: &Constituicao) -> Resultado<Self> {
        let textos = |lista: &[&str]| lista.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        Ok(Pedido {
            pasta: pasta.to_path_buf(),
            executavel: if ajustes.ferramenta == Ferramenta::CopilotCli { &config.executavel_copilot } else { &config.executavel_claude }.clone(),
            modelo: ajustes.modelo.clone(),
            esforco: ajustes.esforco.clone(),
            sistema: String::new(),
            mensagem: String::new(),
            ferramentas: textos(perfil.ferramentas),
            negar: textos(equipe::PROIBIDOS).into_iter().chain(constituicao::regras_de_bloqueio(constituicao)).collect(),
            edita: false,
            schema: serde_json::to_string(&serde_json::from_str::<Value>(perfil.schema)?)?,
            ambiente: Vec::new(),
            diretorios_extras: Vec::new(),
            mcp: None,
            permitir_extra: Vec::new(),
        })
    }
}

/// O que voltou da execução.
#[derive(Debug, Clone, Default)]
pub struct Saida {
    pub ok: bool,
    pub estruturado: Option<Value>,
    pub texto: String,
    pub custo_usd: f64,
    pub tokens_entrada: u64,
    pub tokens_saida: u64,
    pub duracao_ms: u64,
    pub erro: String,
}

impl Saida {
    /// Com o que uma tentativa anterior já tinha gastado.
    pub fn somada_a(mut self, outra: &Saida) -> Self {
        self.custo_usd += outra.custo_usd;
        self.tokens_entrada += outra.tokens_entrada;
        self.tokens_saida += outra.tokens_saida;
        self.duracao_ms += outra.duracao_ms;
        self
    }
}

/// O que a tela mostra de cada ferramenta.
#[derive(Serialize, Clone, Debug)]
pub struct InfoFerramenta {
    pub id: Ferramenta,
    pub nome: &'static str,
    pub descricao: &'static str,
    /// Modelos sugeridos: (id, rótulo). Dá para digitar outro.
    pub modelos: Vec<(&'static str, &'static str)>,
    /// O que ela não garante, para a tela avisar.
    pub limites: &'static str,
    /// O executável foi encontrado nesta máquina?
    pub instalada: bool,
}

pub fn catalogo(executavel_claude: &str, executavel_copilot: &str) -> Vec<InfoFerramenta> {
    vec![
        InfoFerramenta {
            id: Ferramenta::ClaudeCode,
            nome: "Claude Code",
            descricao: "CLI do Claude, sem janela. Resposta validada por schema, custo e tokens por execução.",
            modelos: vec![
                ("haiku", "Haiku (o mais recente)"),
                ("sonnet", "Sonnet (o mais recente)"),
                ("opus", "Opus (o mais recente)"),
                ("claude-haiku-5-5", "Claude Haiku 5.5"),
                ("claude-sonnet-5-5", "Claude Sonnet 5.5"),
                ("claude-opus-5-5", "Claude Opus 5.5"),
                ("claude-fable-5-2", "Claude Fable 5.2"),
            ],
            limites: "",
            instalada: claude::localizar(executavel_claude).is_ok(),
        },
        InfoFerramenta {
            id: Ferramenta::CopilotCli,
            nome: "GitHub Copilot CLI",
            descricao: "CLI do Copilot (`copilot -p`), sem janela. Usa os modelos da sua assinatura do Copilot.",
            modelos: vec![
                ("claude-sonnet-5.5", "Claude Sonnet 5.5"),
                ("claude-haiku-5.5", "Claude Haiku 5.5"),
                ("claude-opus-5.5", "Claude Opus 5.5"),
                ("claude-fable-5.2", "Claude Fable 5.2"),
                ("gpt-6.2-sol", "GPT-6.2 Sol"),
                ("gpt-6.2-astra", "GPT-6.2 Astra"),
                ("gemini-4-neon", "Gemini 4 Neon"),
            ],
            limites: "Sem custo por execução. Arquivos protegidos só são conferidos pelo gate.",
            instalada: copilot::localizar_cli(executavel_copilot).is_ok(),
        },
        InfoFerramenta {
            id: Ferramenta::CopilotVscode,
            nome: "Copilot no VS Code",
            descricao: "Abre o pedido no chat do Copilot (modo agente) no VS Code: você acompanha e aprova lá.",
            modelos: vec![],
            limites: "O modelo é o escolhido no chat do VS Code. Sem custo por execução e sem variáveis de ambiente; só o gate confere os protegidos.",
            instalada: copilot::localizar_vscode().is_ok(),
        },
    ]
}

/// Roda o pedido na ferramenta escolhida. `arquivo_resposta`: onde o chat do VS Code
/// grava o JSON (as outras ignoram).
pub fn executar(ferramenta: Ferramenta, pedido: Pedido, arquivo_resposta: &Path, andamento: &dyn Andamento) -> Resultado<Saida> {
    match ferramenta {
        Ferramenta::ClaudeCode => claude::executar(pedido, andamento),
        Ferramenta::CopilotCli => copilot::executar_cli(pedido, andamento),
        Ferramenta::CopilotVscode => copilot::executar_vscode(pedido, arquivo_resposta, andamento),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn toda_ferramenta_esta_no_catalogo() {
        let c = catalogo("", "");
        for f in [Ferramenta::ClaudeCode, Ferramenta::CopilotCli, Ferramenta::CopilotVscode] {
            assert!(c.iter().any(|i| i.id == f), "{f:?}");
        }
        // Quem não garante tudo diz o que falta.
        assert!(c.iter().filter(|i| i.id != Ferramenta::ClaudeCode).all(|i| !i.limites.is_empty()));
    }
}
