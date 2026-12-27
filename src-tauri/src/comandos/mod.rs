//! Tudo o que uma tela pode pedir ao Rust: a tabela de comandos.
//!
//! A janela chama `invoke("chamar", { comando, args })`; o celular e o outro PC mandam o
//! mesmo nome e os mesmos argumentos por HTTP (`remoto.rs`). Os dois caem aqui, e um
//! comando se escreve uma vez só, numa linha da tabela do assunto dele:
//!
//! | Arquivo           | Comandos |
//! |-------------------|----------|
//! | `task.rs`         | a task: etapas, decisões, critérios, agentes |
//! | `projeto.rs`      | projeto, workspaces, equipe, Constituição, ambiente, análises, diff |
//! | `integracoes.rs`  | Jira, GitHub, Entrada, avisos no canal |
//! | `app.rs`          | esta máquina: janela, aparência, widget, celular, outro PC, atualização |
//!
//! `comando.rs` diz o que é um comando e o que ele recebe; `execucao.rs` cuida dos que
//! demoram (a vaga única, o progresso e o Parar). Nenhuma regra de negócio mora aqui.

mod app;
mod comando;
mod execucao;
mod integracoes;
mod projeto;
mod task;

use std::collections::HashMap;
use std::sync::LazyLock;

use serde_json::Value;
use tauri::ipc::Response;
use tauri::{AppHandle, Manager, WebviewWindow};

use crate::erro::Resultado;
use crate::outro_pc::OutroPc;
use crate::regra;
use comando::{sem_acesso, Comando, Pedido};

/// Uma resposta já em JSON, pronta para a janela ou para a rede.
pub type Json = String;

static TABELA: LazyLock<HashMap<&'static str, Comando>> = LazyLock::new(|| todos().map(|c| (c.nome, c)).collect());

fn todos() -> impl Iterator<Item = Comando> {
    [task::comandos(), projeto::comandos(), integracoes::comandos(), app::comandos()].into_iter().flatten()
}

/// O único comando do Tauri. Fora da thread da janela, para a tela nunca travar.
#[tauri::command]
pub async fn chamar(janela: WebviewWindow, comando: String, args: Value) -> Resultado<Response> {
    tauri::async_runtime::spawn_blocking(move || da_janela(&janela, &comando, &args))
        .await
        .map_err(|e| regra!("A execução falhou: {e}"))?
        .map(Response::new)
}

/// Controlando outro PC, o trabalho acontece lá; aqui ficam só os comandos desta máquina.
fn da_janela(janela: &WebviewWindow, nome: &str, args: &Value) -> Resultado<Json> {
    let app = janela.app_handle();
    let c = TABELA.get(nome).ok_or_else(|| regra!("Comando desconhecido: {nome}"))?;
    let outro = app.state::<OutroPc>();
    if outro.atual().is_none() || c.fica_aqui {
        c.atender(&Pedido::novo(app, Some(janela), args)?)
    } else if c.demora {
        outro.seguir(nome, args, |linha| execucao::mostrar(app, linha))
    } else {
        outro.chamar(nome, args)
    }
}

/// O mesmo comando, pedido pelo celular ou por outro PC.
pub fn da_rede(app: &AppHandle, nome: &str, args: &Value) -> Resultado<Json> {
    TABELA.get(nome).ok_or_else(|| sem_acesso(nome))?.atender(&Pedido::novo(app, None, args)?)
}

#[cfg(test)]
mod testes;
