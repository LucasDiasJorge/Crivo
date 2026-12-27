//! Os comandos desta máquina: a janela, a aparência, o widget, o acesso pelo celular, o
//! outro PC e a atualização do app. Os que mostram algo daqui não vão para o outro PC.

use serde_json::{json, Value};
use tauri::{Emitter, Manager};
use tauri_plugin_opener::OpenerExt;

use super::comando::{comando, do_projeto, Comando};
use crate::aparencia::{self, Aparencia};
use crate::diario::Diario;
use crate::erro::Erro;
use crate::i18n::{self, Idioma};
use crate::outro_pc::{self, OutroPc};
use crate::processo::ProcessoAtual;
use crate::remoto::Remoto;
use crate::widget::{self, Contexto, ContextoAtual};
use crate::{aparelhos, atualizacao, aviso_do_sistema, painel, regra, usuario};

/// Para todas as janelas quando este Crivo conecta ou desconecta de outro PC.
const EVENTO_OUTRO_PC: &str = "outro-pc";
/// Para a outra janela (o widget) quando a aparência muda.
const EVENTO_APARENCIA: &str = "aparencia";
/// "Abrir no Crivo", no widget: a janela principal vai para a task.
const EVENTO_ABRIR: &str = "widget-abrir";

pub fn comandos() -> Vec<Comando> {
    let daqui = [janela(), aparencia_e_widget(), rede(), versao()].into_iter().flatten().map(Comando::desta_maquina);
    daqui.chain(o_que_o_celular_tambem_ve()).collect()
}

fn o_que_o_celular_tambem_ve() -> Vec<Comando> {
    vec![
        // Cada PC tem a sua; o celular copia a do PC dele.
        comando("ler_aparencia", |p| Ok(aparencia::ler(&p.dir))).de_cada_pc(),
        comando("parar_execucao", |p| Ok(p.app.state::<ProcessoAtual>().parar())),
        // O resumo do projeto para o widget e os do Android, com o que está rodando agora.
        do_projeto("painel_do_projeto", |p, projeto| {
            let mut resumo = painel::resumo_dividido(projeto)?;
            p.app.state::<Diario>().no_painel(&mut resumo);
            // Os do Android mandam o idioma: lá não há a tradução da tela, e só cabe uma linha
            // (melhor o que o agente pensa do que o arquivo que ele lê).
            if let Some(idioma) = p.arg::<Option<&str>>("idioma")? {
                if let Some(pensamento) = resumo.pensamentos.first() {
                    resumo.ultima_linha = pensamento.clone();
                }
                painel::traduzir(&mut resumo, Idioma::do_codigo(idioma));
            }
            Ok(resumo)
        }),
    ]
}

/// A barra de título é da tela (a janela não tem a do Windows): os botões chamam estes.
fn janela() -> Vec<Comando> {
    vec![
        comando("janela_minimizar", |p| Ok(p.janela()?.minimize()?)),
        // Devolve se ficou maximizada (para trocar o ícone).
        comando("janela_alternar_maximizar", |p| {
            let janela = p.janela()?;
            if janela.is_maximized()? {
                janela.unmaximize()?;
            } else {
                janela.maximize()?;
            }
            Ok(janela.is_maximized()?)
        }),
        comando("janela_maximizada", |p| Ok(p.janela()?.is_maximized()?)),
        // O `on_window_event` de main.rs para o que estiver rodando.
        comando("janela_fechar", |p| Ok(p.janela()?.close()?)),
        // O aviso do Windows de que um agente terminou, falhou ou perguntou algo.
        comando("avisar_no_sistema", |p| aviso_do_sistema::avisar(p.app, p.arg("titulo")?, p.arg("texto")?)),
    ]
}

fn aparencia_e_widget() -> Vec<Comando> {
    vec![
        // Grava e aplica na janela (tema da barra de título e efeito); as cores, a tela troca.
        comando("definir_aparencia", |p| {
            let nova: Aparencia = p.arg("aparencia")?;
            aparencia::gravar(&p.dir, &nova)?;
            i18n::definir(nova.idioma);
            if let Some(janela) = p.app.get_webview_window("main") {
                aparencia::aplicar(&janela, &nova)?;
            }
            let _ = p.app.emit(EVENTO_APARENCIA, nova);
            Ok(nova)
        }),
        comando("widget_situacao", |p| Ok(widget::ler(&p.dir))),
        // Abre ou fecha o widget. Devolve se ficou aberto.
        comando("widget_alternar", |p| widget::alternar(p.app)),
        comando("widget_fixar", |p| widget::fixar(p.app, p.arg("sempre_na_frente")?)),
        comando("widget_abrir_task", |p| {
            aviso_do_sistema::trazer_para_a_frente(p.app);
            Ok(p.app.emit(EVENTO_ABRIR, json!({ "pasta": p.arg::<&str>("pasta")?, "task_id": p.task_id()? }))?)
        }),
        // O projeto e a task da janela principal: o widget mostra estes.
        comando("contexto_atual", |p| Ok(p.app.state::<Contexto>().ler())),
        comando("definir_contexto", |p| {
            let novo = ContextoAtual { pasta: p.arg("pasta")?, task_id: p.arg("task_id")? };
            p.app.state::<Contexto>().definir(novo.clone());
            Ok(p.app.emit(widget::EVENTO_CONTEXTO, novo)?)
        }),
    ]
}

/// O acesso pelo celular (remoto.rs) e o controle de outro PC (outro_pc.rs).
fn rede() -> Vec<Comando> {
    vec![
        comando("remoto_situacao", |p| Ok(p.app.state::<Remoto>().situacao())),
        // Liga, ou gera um código novo se já estava ligado.
        comando("remoto_ligar", |p| p.app.state::<Remoto>().ligar(p.app)),
        comando("remoto_desligar", |p| {
            let remoto = p.app.state::<Remoto>();
            remoto.desligar();
            Ok(remoto.situacao())
        }),
        // Os celulares com "Manter conectado".
        comando("aparelhos_listar", |p| Ok(aparelhos::listar(&p.dir))),
        comando("aparelhos_esquecer", |p| aparelhos::esquecer(&p.dir, p.arg("id")?).map(|_| aparelhos::listar(&p.dir))),
        comando("outro_pc_situacao", |p| Ok(p.app.state::<OutroPc>().situacao())),
        // O endereço pode ser o link do QR code. As janelas recarregam.
        comando("outro_pc_conectar", |p| {
            let outro = p.app.state::<OutroPc>();
            outro.conectar(&p.dir, outro_pc::ler_convite(p.arg("endereco")?, p.arg("codigo")?))?;
            Ok(p.app.emit(EVENTO_OUTRO_PC, outro.situacao())?)
        }),
        comando("outro_pc_desconectar", |p| {
            p.app.state::<OutroPc>().desconectar(&p.dir);
            Ok(p.app.emit(EVENTO_OUTRO_PC, Value::Null)?)
        }),
    ]
}

fn versao() -> Vec<Comando> {
    vec![
        comando("versao_app", |_| Ok(atualizacao::ATUAL)),
        // Para a saudação do Início.
        comando("nome_usuario", |_| Ok(usuario::nome())),
        // Há uma release mais nova que este app?
        comando("verificar_atualizacao", |_| Ok(atualizacao::comparar(&atualizacao::ultima()?, atualizacao::ATUAL, cfg!(windows)))),
        comando("abrir_pagina_da_versao", |p| p.app.opener().open_url(atualizacao::PAGINA, None::<&str>).map_err(|e| Erro::Tauri(e.to_string()))),
        // Baixa e abre o instalador, e fecha o app para ele poder trocar os arquivos. Ocupa a
        // vaga até o fim: nada começa a rodar durante o download.
        comando("instalar_atualizacao", |p| {
            if !cfg!(windows) {
                return Err(regra!("A instalação automática só existe no Windows. Baixe pela página da release."));
            }
            let pasta = std::env::temp_dir().join("crivo-atualizacao");
            let instalador = atualizacao::baixar(&atualizacao::ultima()?, atualizacao::ATUAL, &pasta, atualizacao::buscar)?;
            std::process::Command::new(&instalador).spawn()?;
            p.app.state::<Remoto>().desligar();
            p.app.exit(0);
            Ok(())
        })
        .ocupando("Atualizando o Crivo"),
    ]
}
