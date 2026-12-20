//! Crivo — ponto de entrada do app.
//!
//! Este arquivo só monta o app Tauri: registra os plugins, o estado global e a
//! lista de comandos que o front pode chamar. Nenhuma regra de negócio mora aqui.
//!
//! Mapa das camadas (de fora para dentro):
//!
//! ```text
//!  front (src/*.ts)  ──invoke──▶  comandos.rs   adaptador Tauri: traduz o pedido, sem regra
//!                                     │
//!                                     ▼
//!                                  fluxo.rs     casos de uso: abrir task, avançar, rodar funcionário…
//!                                     │
//!          ┌──────────────┬───────────┼─────────────┬──────────────┐
//!          ▼              ▼           ▼             ▼              ▼
//!     spec / gates    prompts /    armazem      claude / git /   projeto /
//!     (regras puras)  saidas /     (disco:      verificacao /    memoria
//!                     equipe       .memoria)    processo (SO)
//! ```

// Em release, esconde a janela de console que o Windows abriria junto do app.
// Em debug (`npm run dev`) o console fica, para você ver os `eprintln!`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// Cada `mod` abaixo corresponde a um arquivo em src/. A ordem não importa.
mod ambiente;
mod analises;
mod aparencia;
mod armazem;
mod biblioteca;
mod claude;
mod comandos;
mod entrada;
mod constituicao;
mod copilot;
mod equipe;
mod erro;
mod ferramentas;
mod fluxo;
mod gates;
mod git;
mod integracoes;
mod memoria;
mod migracao;
mod modelo;
mod multiprojeto;
mod processo;
mod projeto;
mod prompts;
mod relatorio;
mod remoto;
mod rodando;
mod saidas;
mod spec;
mod verificacao;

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
        .manage(remoto::Diario::default())
        // A Entrada: tasks do Jira e issues do GitHub do projeto aberto, ao vivo.
        .manage(entrada::Entrada::default())
        // A janela é criada aqui, e não no tauri.conf.json, por três motivos:
        // nasce transparente (para o tema Vidro), sem a moldura do sistema (a
        // barra de título é da própria tela: src/componentes/barra-titulo.ts) e
        // já recebe a aparência salva, antes da primeira pintura.
        .setup(|app| {
            // O app se chamava TaskFlow Lite: na primeira vez, traz a configuração de lá.
            let dir_config = app.path().app_config_dir()?;
            if let Err(e) = migracao::trazer_configuracao_antiga(&dir_config) {
                eprintln!("Não consegui trazer a configuração do TaskFlow Lite: {e}");
            }
            let salva = aparencia::ler(&dir_config);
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
            Ok(())
        })
        // Fechar a janela (pelo botão, Alt+F4 ou barra de tarefas) para o Claude
        // ou o teste em andamento: sem isso, o processo seguiria sozinho.
        .on_window_event(|janela, evento| {
            if let WindowEvent::CloseRequested { .. } = evento {
                janela.state::<processo::ProcessoAtual>().parar();
                janela.state::<remoto::Remoto>().desligar();
            }
        })
        // Todo comando chamável pelo front precisa estar nesta lista.
        .invoke_handler(tauri::generate_handler![
            comandos::escolher_pasta,
            comandos::projetos_recentes,
            comandos::abrir_projeto,
            comandos::preparar_projeto,
            comandos::salvar_config,
            comandos::listar_equipe,
            comandos::personalizar_skill,
            comandos::restaurar_skill,
            comandos::abrir_arquivo,
            comandos::criar_task,
            comandos::abrir_task,
            comandos::salvar_spec,
            comandos::aprovar_plano,
            comandos::avancar,
            comandos::voltar,
            comandos::executar,
            comandos::parar_execucao,
            comandos::rodar_verificacao,
            comandos::aplicar_proposta,
            comandos::descartar_proposta,
            comandos::decidir_achado,
            comandos::gravar_memoria,
            comandos::tabela_evidencias,
            comandos::ler_constituicao,
            comandos::salvar_constituicao,
            comandos::ler_ambiente,
            comandos::salvar_ambiente,
            comandos::abrir_pasta_dados,
            comandos::listar_ferramentas,
            comandos::orientar,
            comandos::ajustar_criterio,
            comandos::adiar_checagem,
            comandos::nova_pendencia,
            comandos::resolver_pendencia,
            comandos::intervir,
            comandos::desativar_nota,
            comandos::ler_analises,
            comandos::executar_analise,
            comandos::aplicar_harness,
            comandos::abrir_relatorio,
            comandos::ler_integracoes,
            comandos::salvar_integracoes,
            comandos::guardar_token_jira,
            comandos::esquecer_token_jira,
            comandos::ler_entrada,
            comandos::atualizar_entrada,
            comandos::criar_task_de_item,
            comandos::definir_projetos_da_task,
            comandos::listar_biblioteca,
            comandos::salvar_conceito,
            comandos::apagar_conceito,
            comandos::adicionar_exemplo,
            comandos::previa_prompt,
            comandos::remoto_situacao,
            comandos::remoto_ligar,
            comandos::remoto_desligar,
            comandos::janela_minimizar,
            comandos::janela_alternar_maximizar,
            comandos::janela_maximizada,
            comandos::janela_fechar,
            comandos::ler_aparencia,
            comandos::definir_aparencia,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o Crivo");
}
