//! Crivo — ponto de entrada do app.
//!
//! Este arquivo só monta o app Tauri: registra os plugins e o estado global, e abre a
//! janela. Nenhuma regra de negócio mora aqui.
//!
//! Mapa das camadas (de fora para dentro):
//!
//! ```text
//!  front (src/*.ts) ──invoke──▶ comandos/ ◀──HTTP── remoto.rs (celular, outro PC, widget do celular)
//!                                   │        a tabela dos comandos: traduz o pedido, sem regra
//!                                   ▼
//!                                fluxo/      casos de uso: abrir task, avançar, rodar agente…
//!                                   │
//!          ┌──────────────┬─────────┼───────────┬────────────────┐
//!          ▼              ▼         ▼           ▼                ▼
//!     spec / gates    prompts /  armazem    ferramentas      projeto /
//!     (regras puras)  saidas /   (disco:    (claude, copilot) memoria
//!                     equipe     .memoria)  git / processo
//! ```

// Em release, esconde a janela de console que o Windows abriria junto do app.
// Em debug (`npm run dev`) o console fica, para você ver os `eprintln!`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// Cada `mod` abaixo corresponde a um arquivo (ou a uma pasta) em src/. A ordem não importa.
mod ambiente;
mod analises;
mod andamento;
mod anexos;
mod anexos_da_task;
mod aparelhos;
mod aparencia;
mod armazem;
mod atualizacao;
mod aviso_do_sistema;
mod avisos;
mod biblioteca;
mod claude;
mod comandos;
mod conferido;
mod constituicao;
mod contrato;
mod copia;
mod copia_da_memoria;
mod copilot;
mod descanso;
mod diario;
mod diff;
mod entrada;
mod equipe;
mod erro;
mod erros_repetidos;
mod exportar;
mod ferramentas;
mod fluxo;
mod gates;
mod git;
mod i18n;
mod integracoes;
mod memoria;
mod migracoes;
mod modelo;
mod multiprojeto;
mod outro_pc;
mod painel;
mod piloto;
mod processo;
mod projeto;
mod prompts;
mod rede;
mod reinicio;
mod relatorio;
mod remoto;
mod rodando;
mod saidas;
mod scripts;
mod scripts_da_task;
mod scripts_qa;
mod sincronizar;
mod spec;
mod tags;
mod tentativas;
mod usuario;
mod verificacao;
mod voltar_atras;
mod widget;
mod workspace;

use tauri::{Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

fn main() {
    tauri::Builder::default()
        // Plugins oficiais usados pelo Rust (o JS não acessa eles diretamente).
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        // Estado global: guarda o processo em andamento (Claude ou testes),
        // para impedir duas execuções ao mesmo tempo e permitir "Parar".
        .manage(processo::ProcessoAtual::default())
        // Acesso pelo celular (desligado até você ligar) e o diário das execuções.
        .manage(remoto::Remoto::default())
        .manage(diario::Diario::default())
        // A Entrada: tasks do Jira e issues do GitHub do projeto aberto, ao vivo.
        .manage(entrada::Entrada::default())
        // O projeto e a task da janela principal (o widget mostra estes).
        .manage(widget::Contexto::default())
        // A conexão com outro PC, quando este Crivo é o controle remoto.
        .manage(outro_pc::OutroPc::default())
        // A janela é criada aqui, e não no tauri.conf.json, por três motivos:
        // nasce transparente (para o tema Vidro), sem a moldura do sistema (a
        // barra de título é da própria tela: src/componentes/barra-titulo.ts) e
        // já recebe a aparência salva, antes da primeira pintura.
        .setup(|app| {
            let dir_config = app.path().app_config_dir()?;
            app.state::<outro_pc::OutroPc>().carregar(&dir_config);
            workspace::iniciar(&dir_config);
            let salva = aparencia::ler(&dir_config);
            i18n::definir(salva.idioma);
            let construtor = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("Crivo")
                .inner_size(1320.0, 860.0)
                .min_inner_size(960.0, 620.0)
                .decorations(false)
                .transparent(true)
                .initialization_script(aparencia::script_inicial(&salva));
            // No Windows, sem a "redirection bitmap" a janela não tem uma superfície
            // própria pintada de branco por trás da página: o Mica/Acrílico aparece.
            #[cfg(windows)]
            let construtor = construtor.no_redirection_bitmap(true);
            let janela = construtor.build()?;
            aparencia::aplicar(&janela, &salva)?;
            entrada::iniciar(app.handle().clone());
            // O widget, se estava aberto, volta onde estava.
            widget::reabrir(app.handle());
            Ok(())
        })
        // Fechar a janela (pelo botão, Alt+F4 ou barra de tarefas) para o Claude
        // ou o teste em andamento: sem isso, o processo seguiria sozinho.
        // O widget só lembra onde ficou (e não volta se foi fechado à mão).
        .on_window_event(|janela, evento| {
            if janela.label() != "main" {
                match evento {
                    WindowEvent::Moved(_) | WindowEvent::Resized(_) => widget::mexeu(janela),
                    WindowEvent::CloseRequested { .. } => widget::fechado(janela),
                    _ => {}
                }
                return;
            }
            if let WindowEvent::Resized(_) = evento {
                descanso::ao_mudar_de_tamanho(janela);
            }
            if let WindowEvent::CloseRequested { .. } = evento {
                janela.state::<processo::ProcessoAtual>().parar();
                janela.state::<remoto::Remoto>().desligar();
                widget::encerrar(janela.app_handle());
            }
        })
        .invoke_handler(tauri::generate_handler![comandos::chamar])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o Crivo");
}
