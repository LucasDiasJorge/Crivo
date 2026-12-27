//! GitHub Copilot como ferramenta de um agente: a CLI e o chat do VS Code.
//!
//! O Copilot não tem resposta por JSON Schema nem relatório de custo. O app pede
//! a resposta no formato do schema e a lê de um jeito que cada um permite:
//!
//! - **CLI** (`copilot -p`): a última mensagem traz o JSON num bloco ```json;
//!   o app lê da saída do processo (`cli.rs`).
//! - **VS Code** (`code chat -m agent`): não há saída para ler, então o agente
//!   grava o JSON num arquivo combinado (`.memoria/tasks/<id>/.resposta-<ação>.json`)
//!   e o app espera o arquivo aparecer. Você acompanha e aprova no VS Code.
//!   Enquanto espera, o painel de progresso oferece: abrir o VS Code, mandar o
//!   pedido de novo ao chat, abrir ou copiar o pedido (salvo em
//!   `.pedido-<ação>.md`, ao lado) e colar a resposta à mão (`vscode.rs`).
//!
//! Os comandos de Git proibidos viram `--deny-tool=shell(git …)` na CLI.
//! Quem só lê também recebe `--deny-tool=write`.

mod cli;
mod programa;
mod vscode;

use serde_json::Value;

use crate::andamento::Andamento;
use crate::erro::Resultado;
use crate::ferramentas::{Pedido, Saida};
use crate::processo::sem_janela;
use crate::regra;

pub use cli::executar_cli;
pub(crate) use programa::no_path;
pub use programa::{localizar_cli, localizar_vscode};
pub use vscode::*;

/// Sistema + mensagem + como entregar a resposta.
fn prompt_completo(p: &Pedido, entrega: &str) -> String {
    let schema = serde_json::from_str::<Value>(&p.schema).map(|v| serde_json::to_string_pretty(&v).unwrap_or_default()).unwrap_or_else(|_| p.schema.clone());
    format!(
        "{}\n\n---\n\n{}\n\n## Como entregar a resposta\n\n{entrega}\n\nO JSON segue exatamente este JSON Schema:\n\n```json\n{schema}\n```\n",
        p.sistema.trim(),
        p.mensagem.trim()
    )
}

/// Acha o JSON da resposta num texto: o do último bloco ```json, ou o último objeto
/// solto. Sempre o objeto **inteiro**, nunca um que está dentro de outro.
pub fn extrair_json(texto: &str) -> Option<Value> {
    ultimo_objeto(texto, "```json").or_else(|| ultimo_objeto(texto, "{"))
}

/// Tenta ler um objeto a partir de cada `marca`, da esquerda para a direita. O que está
/// dentro de um objeto já lido é pulado: pode haver `{` e até ```json nos textos dele.
fn ultimo_objeto(texto: &str, marca: &str) -> Option<Value> {
    let mut ultimo = None;
    let mut de = 0;
    while let Some(i) = texto[de..].find(marca) {
        let marca_em = de + i;
        let inicio = if marca == "{" { marca_em } else { marca_em + marca.len() };
        let mut leitor = serde_json::Deserializer::from_str(&texto[inicio..]).into_iter::<Value>();
        de = match leitor.next() {
            Some(Ok(v @ Value::Object(_))) => {
                ultimo = Some(v);
                inicio + leitor.byte_offset()
            }
            _ => marca_em + marca.len(),
        };
    }
    ultimo
}

#[cfg(test)]
mod testes;
