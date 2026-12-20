//! As ferramentas de IA que um funcionário pode usar, e o que cada uma garante.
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

use std::path::Path;

use serde::Serialize;

use crate::claude::{self, Pedido, Saida};
use crate::copilot;
use crate::erro::Resultado;
use crate::modelo::Ferramenta;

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

/// Roda o pedido na ferramenta escolhida.
///
/// - `arquivo_resposta`: onde o chat do VS Code grava o JSON (as outras ignoram);
/// - `ao_iniciar(pid)`: para o botão Parar matar o processo;
/// - `deve_parar()`: para quem espera sem processo (o VS Code);
/// - `ao_progresso(linha)`: cada passo, para a tela.
pub fn executar(
    ferramenta: Ferramenta,
    pedido: Pedido,
    arquivo_resposta: &Path,
    ao_iniciar: impl FnOnce(u32),
    deve_parar: impl Fn() -> bool,
    ao_progresso: impl FnMut(String),
) -> Resultado<Saida> {
    match ferramenta {
        Ferramenta::ClaudeCode => claude::executar(pedido, ao_iniciar, ao_progresso),
        Ferramenta::CopilotCli => copilot::executar_cli(pedido, ao_iniciar, ao_progresso),
        Ferramenta::CopilotVscode => copilot::executar_vscode(pedido, arquivo_resposta, deve_parar, ao_progresso),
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
