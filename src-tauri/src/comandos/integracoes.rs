//! Os comandos do que está fora do projeto: Jira, GitHub, a Entrada, o canal de avisos e o
//! chat do VS Code. Os segredos (token e webhook) nunca passam pela rede.

use serde_json::json;
use tauri::Manager;

use super::comando::{comando, do_projeto, Comando, Pedido};
use super::projeto::SEGREDOS;
use crate::entrada::{self, Entrada};
use crate::erro::Resultado;
use crate::i18n::Idioma;
use crate::integracoes::{self, VisaoIntegracoes};
use crate::processo::ProcessoAtual;
use crate::{avisos, copilot};

const CANAL: &str = "Os avisos no Slack e no Teams se configuram no próprio PC: o endereço deles é um segredo.";

pub fn comandos() -> Vec<Comando> {
    let mut todos = jira_e_github();
    todos.extend(canal());
    todos.extend(chat_do_vscode());
    todos
}

/// Mudou o Jira ou o GitHub: a Entrada busca de novo, e a tela recebe como ficou.
fn mudaram(p: &Pedido) -> Resultado<VisaoIntegracoes> {
    p.app.state::<Entrada>().atualizar_agora();
    Ok(integracoes::visao(&p.dir))
}

fn jira_e_github() -> Vec<Comando> {
    vec![
        comando("ler_integracoes", |p| Ok(integracoes::visao(&p.dir))),
        comando("salvar_integracoes", |p| integracoes::gravar_config(&p.dir, &p.arg("config")?).and_then(|_| mudaram(p))),
        // O token vai direto para o Gerenciador de Credenciais do Windows.
        comando("guardar_token_jira", |p| integracoes::guardar_token(&integracoes::ler_config(&p.dir).jira_url, p.arg("token")?).and_then(|_| mudaram(p))).so_no_pc(SEGREDOS),
        comando("esquecer_token_jira", |p| {
            integracoes::esquecer_token(&integracoes::ler_config(&p.dir).jira_url);
            Ok(integracoes::visao(&p.dir))
        })
        .so_no_pc(SEGREDOS),
        // Com `pasta`, a desse projeto; sem, a do que está aberto nesta janela.
        comando("ler_entrada", |p| {
            let entrada = p.app.state::<Entrada>();
            Ok(match p.arg::<Option<&str>>("pasta")? {
                Some(_) => entrada.ver_projeto(&p.dir, &p.projeto()?),
                None => entrada.ler(),
            })
        }),
        do_projeto("procurar_itens", |p, projeto| Ok(entrada::procurar(&p.dir, projeto, p.arg("texto")?))),
        comando("atualizar_entrada", |p| {
            p.app.state::<Entrada>().atualizar_agora();
            Ok(())
        }),
    ]
}

/// Os avisos no Slack ou no Teams, e os que o celular busca.
fn canal() -> Vec<Comando> {
    vec![
        comando("ler_avisos", |p| Ok(avisos::visao(&p.dir))).so_no_pc(CANAL),
        comando("salvar_avisos", |p| avisos::gravar_config(&p.dir, &p.arg("config")?).map(|_| avisos::visao(&p.dir))).so_no_pc(CANAL),
        comando("guardar_webhook", |p| avisos::guardar_webhook(p.arg("endereco")?).map(|_| avisos::visao(&p.dir))).so_no_pc(CANAL),
        comando("esquecer_webhook", |p| {
            avisos::esquecer_webhook();
            Ok(avisos::visao(&p.dir))
        })
        .so_no_pc(CANAL),
        comando("testar_aviso", |p| avisos::testar().map(|_| avisos::visao(&p.dir))).so_no_pc(CANAL),
        // O que aconteceu desde a última vez que este celular perguntou.
        comando("avisos_novos", |p| {
            let mut novos = serde_json::to_value(avisos::novos(p.arg("sessao")?, p.arg("desde")?, Idioma::do_codigo(p.arg("idioma")?)))?;
            novos["ocupado"] = json!(p.app.state::<ProcessoAtual>().ocupado().is_some());
            Ok(novos)
        }),
    ]
}

/// O pedido que espera a resposta no chat do VS Code (Copilot).
fn chat_do_vscode() -> Vec<Comando> {
    vec![
        comando("vscode_situacao", |_| Ok(copilot::espera_atual())),
        comando("vscode_reenviar", |_| copilot::reenviar()),
        comando("vscode_abrir", |p| copilot::abrir_no_vscode(p.arg("pedido")?)),
        comando("vscode_colar_resposta", |p| copilot::colar_resposta(p.arg("texto")?)),
    ]
}
