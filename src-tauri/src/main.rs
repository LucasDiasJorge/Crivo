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
//!                                  fluxo.rs     casos de uso: abrir task, avançar, rodar agente…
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
mod anexos;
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
mod sincronizar;
mod scripts_da_task;
mod scripts_qa;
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
        .manage(remoto::Diario::default())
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
        // Todo comando chamável pelo front precisa estar nesta lista.
        .invoke_handler(tauri::generate_handler![
            comandos::escolher_pasta,
            comandos::projetos_recentes,
            comandos::indice_da_busca,
            comandos::abrir_projeto,
            comandos::preparar_projeto,
            comandos::listar_workspaces,
            comandos::criar_workspace,
            comandos::salvar_workspace,
            comandos::apagar_workspace,
            comandos::importar_workspace,
            comandos::abrir_no_vscode,
            comandos::listar_diff,
            comandos::ler_diff,
            comandos::salvar_config,
            comandos::listar_equipe,
            comandos::personalizar_skill,
            comandos::restaurar_skill,
            comandos::abrir_arquivo,
            comandos::criar_task,
            comandos::abrir_task,
            comandos::apagar_task,
            comandos::definir_tipo,
            comandos::gravar_criterio,
            comandos::dividir_task,
            comandos::liberar_teto,
            comandos::esquecer_interrompida,
            comandos::criar_branch,
            comandos::criar_copia,
            comandos::tirar_copia,
            comandos::exportar_scripts,
            comandos::seguir_sozinho,
            comandos::ler_copias,
            comandos::salvar_copias,
            comandos::copiar_memoria,
            comandos::restaurar_memoria,
            comandos::ler_avisos,
            comandos::salvar_avisos,
            comandos::guardar_webhook,
            comandos::esquecer_webhook,
            comandos::testar_aviso,
            comandos::salvar_spec,
            comandos::aprovar_plano,
            comandos::avancar,
            comandos::voltar,
            comandos::voltar_para,
            comandos::reiniciar,
            comandos::desfazer_reinicio,
            comandos::outro_pc_situacao,
            comandos::outro_pc_conectar,
            comandos::outro_pc_desconectar,
            comandos::outro_pc_chamar,
            comandos::outro_pc_progresso,
            comandos::widget_situacao,
            comandos::widget_alternar,
            comandos::widget_fixar,
            comandos::contexto_atual,
            comandos::definir_contexto,
            comandos::painel_do_projeto,
            comandos::widget_avancar,
            comandos::widget_abrir_task,
            comandos::avisar_no_sistema,
            comandos::vscode_situacao,
            comandos::vscode_reenviar,
            comandos::vscode_abrir,
            comandos::vscode_colar_resposta,
            comandos::ver_etapa,
            comandos::executar,
            comandos::parar_execucao,
            comandos::rodar_verificacao,
            comandos::rodar_scripts_qa,
            comandos::voltar_atras,
            comandos::rodar_script,
            comandos::situacao_das_principais,
            comandos::atualizar_com_a_principal,
            comandos::apagar_script,
            comandos::aplicar_proposta,
            comandos::descartar_proposta,
            comandos::decidir_achado,
            comandos::gravar_memoria,
            comandos::tabela_evidencias,
            comandos::ler_constituicao,
            comandos::salvar_constituicao,
            comandos::anexar_na_constituicao,
            comandos::decidir_erro_repetido,
            comandos::descrever_anexo,
            comandos::remover_anexo,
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
            comandos::registrar_reject,
            comandos::marcar_criterio,
            comandos::desativar_nota,
            comandos::responder_perguntas,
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
            comandos::definir_pequena,
            comandos::definir_tags,
            comandos::listar_biblioteca,
            comandos::salvar_conceito,
            comandos::apagar_conceito,
            comandos::adicionar_exemplo,
            comandos::adicionar_pacote,
            comandos::previa_prompt,
            comandos::remoto_situacao,
            comandos::remoto_ligar,
            comandos::remoto_desligar,
            comandos::aparelhos_listar,
            comandos::aparelhos_esquecer,
            comandos::janela_minimizar,
            comandos::janela_alternar_maximizar,
            comandos::janela_maximizada,
            comandos::janela_fechar,
            comandos::ler_aparencia,
            comandos::definir_aparencia,
            comandos::versao_app,
            comandos::nome_usuario,
            comandos::verificar_atualizacao,
            comandos::abrir_pagina_da_versao,
            comandos::instalar_atualizacao,
        ])
        .run(tauri::generate_context!())
        .expect("erro ao iniciar o Crivo");
}
