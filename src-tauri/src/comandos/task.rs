//! Os comandos de uma task. Cada um chama a função de mesmo assunto em `fluxo/`.

use tauri::Manager;

use super::comando::{demora, do_projeto, le_task, muda_task, Comando, Pedido};
use super::execucao::Trabalho;
use crate::entrada::Entrada;
use crate::equipe;
use crate::erro::Resultado;
use crate::fluxo::{self, ProvaDaMarca};
use crate::modelo::TipoPendencia;
use crate::prompts::Acao;

const DO_CODIGO: &str = "A branch e a cópia do código se criam no próprio PC.";

pub fn comandos() -> Vec<Comando> {
    let mut todos = da_task();
    todos.extend(decisoes());
    todos.extend(do_codigo());
    todos.extend(execucoes());
    todos
}

/// A task e as etapas dela.
fn da_task() -> Vec<Comando> {
    vec![
        do_projeto("criar_task", |p, projeto| fluxo::criar_task(projeto, p.arg("titulo")?)),
        do_projeto("criar_task_de_item", |p, projeto| {
            let v = fluxo::criar_task_de_item(projeto, &p.arg("item")?)?;
            p.app.state::<Entrada>().atualizar_agora();
            Ok(v)
        }),
        le_task("abrir_task", |_, projeto, id| fluxo::abrir_task(projeto, id)),
        le_task("ver_etapa", |p, projeto, id| fluxo::ver_etapa(projeto, id, p.arg("etapa")?)),
        // Só com nada rodando: um agente no meio gravaria a task de volta.
        le_task("apagar_task", |p, projeto, id| {
            fluxo::apagar_task(projeto, id)?;
            // O item do Jira ou do GitHub de onde ela veio volta a ficar livre na Entrada.
            p.app.state::<Entrada>().atualizar_agora();
            p.avisar_a_principal("apagada")
        })
        .ocupando("excluindo uma task"),
        muda_task("definir_tipo", |p, projeto, id| fluxo::definir_tipo(projeto, id, p.arg("tipo")?)),
        muda_task("definir_pequena", |p, projeto, id| fluxo::definir_pequena(projeto, id, p.arg("pequena")?)),
        muda_task("definir_tags", |p, projeto, id| fluxo::definir_tags(projeto, id, &p.arg::<Vec<_>>("tags")?)),
        muda_task("carregar_anexos", |p, projeto, id| fluxo::carregar_anexos(&p.dir, projeto, id)),
        muda_task("definir_projetos_da_task", |p, projeto, id| fluxo::definir_projetos_da_task(projeto, id, p.arg("projetos")?)),
        muda_task("dividir_task", |p, projeto, id| fluxo::dividir_task(projeto, id, &p.arg::<Vec<_>>("partes")?)).ocupando("dividindo a task"),
        muda_task("salvar_spec", |p, projeto, id| fluxo::salvar_spec(projeto, id, p.arg("texto")?)),
        muda_task("gravar_criterio", |p, projeto, id| fluxo::gravar_criterio(projeto, id, p.arg("texto")?, p.arg("criterio_id")?, &p.arg("campos")?)),
        muda_task("aprovar_plano", |p, projeto, id| fluxo::aprovar_plano(projeto, id, p.arg("aprovado")?)),
        muda_task("avancar", |p, projeto, id| fluxo::avancar(projeto, id, p.arg("justificativa")?)),
        muda_task("voltar", |_, projeto, id| fluxo::voltar(projeto, id)),
        muda_task("voltar_para", |p, projeto, id| fluxo::voltar_para(projeto, id, p.arg("etapa")?)),
        muda_task("reiniciar", |p, projeto, id| fluxo::reiniciar(projeto, id, p.arg("etapa")?, p.arg("com_codigo")?, p.arg("spec_do_zero")?)).ocupando("reiniciar"),
        muda_task("desfazer_reinicio", |_, projeto, id| fluxo::desfazer_reinicio(projeto, id)).ocupando("desfazer"),
        muda_task("liberar_teto", |p, projeto, id| fluxo::liberar_teto(projeto, id, p.arg("teto_usd")?)),
        muda_task("esquecer_interrompida", |_, projeto, id| fluxo::esquecer_interrompida(projeto, id)),
    ]
}

/// Só importa ao adiar: sem ele, a pendência é de fora do projeto.
fn tipo(p: &Pedido) -> Resultado<TipoPendencia> {
    Ok(p.arg::<Option<_>>("tipo")?.unwrap_or_default())
}

/// O que você decide: propostas, achados, critérios, pendências, memória.
fn decisoes() -> Vec<Comando> {
    vec![
        muda_task("aplicar_proposta", |_, projeto, id| fluxo::aplicar_proposta(projeto, id)),
        muda_task("descartar_proposta", |_, projeto, id| fluxo::descartar_proposta(projeto, id)),
        muda_task("responder_perguntas", |p, projeto, id| fluxo::responder_perguntas(projeto, id, &p.arg::<Vec<_>>("respostas")?)),
        muda_task("decidir_achado", |p, projeto, id| fluxo::decidir_achado(projeto, id, p.arg("achado_id")?, p.arg("decisao")?, p.arg("motivo")?, tipo(p)?)),
        muda_task("orientar", |p, projeto, id| fluxo::orientar(projeto, id, p.arg("item_id")?, p.arg("texto")?)),
        muda_task("ajustar_criterio", |p, projeto, id| fluxo::ajustar_criterio(projeto, id, p.arg("criterio_id")?, p.arg("ajuste")?, p.arg("texto")?, tipo(p)?)),
        muda_task("marcar_criterio", |p, projeto, id| {
            let prova = ProvaDaMarca { evidencia: p.arg("evidencia")?, ressalva: p.arg("ressalva")?, como_rodar: p.arg("como_rodar")? };
            fluxo::marcar_criterio(projeto, id, p.arg("criterio_id")?, p.arg("marca")?, &prova)
        }),
        muda_task("registrar_reject", |p, projeto, id| fluxo::registrar_reject(projeto, id, p.arg("texto")?, p.arg("criterio_id")?, p.arg("esperado")?)),
        muda_task("adiar_checagem", |p, projeto, id| fluxo::adiar_checagem(projeto, id, p.arg("descricao")?, p.arg("tipo")?, p.arg("texto")?)),
        muda_task("nova_pendencia", |p, projeto, id| fluxo::nova_pendencia(projeto, id, p.arg("tipo")?, p.arg("texto")?)),
        muda_task("resolver_pendencia", |p, projeto, id| fluxo::resolver_pendencia(projeto, id, p.arg("pendencia_id")?, p.arg("resolucao")?)),
        muda_task("intervir", |p, projeto, id| fluxo::intervir(projeto, id, p.arg("texto")?, p.arg("na_spec")?)),
        muda_task("desativar_nota", |p, projeto, id| fluxo::desativar_nota(projeto, id, p.arg("nota_id")?)),
        muda_task("gravar_memoria", |p, projeto, id| fluxo::gravar_memoria(projeto, id, &p.arg::<Vec<_>>("itens")?)),
        le_task("tabela_evidencias", |_, projeto, id| fluxo::tabela_evidencias(projeto, id)),
    ]
}

/// O código da task: branch, cópia, desfazer e os scripts dela.
fn do_codigo() -> Vec<Comando> {
    vec![
        muda_task("criar_branch", |p, projeto, id| fluxo::criar_branch(projeto, id, p.arg("nome")?, p.arg("da_principal")?)).ocupando("criando a branch").so_no_pc(DO_CODIGO),
        muda_task("tirar_copia", |_, projeto, id| fluxo::tirar_copia(projeto, id)).ocupando("tirando a cópia do código").so_no_pc(DO_CODIGO),
        muda_task("voltar_atras", |p, projeto, id| fluxo::desfazer_execucao(projeto, id, p.arg("refazer")?)).ocupando("desfazer"),
        le_task("exportar_scripts", |p, projeto, id| fluxo::exportar_scripts(projeto, id, p.arg("destino")?)),
        muda_task("apagar_script", |p, projeto, id| fluxo::apagar_script(projeto, id, p.arg("nome")?)),
    ]
}

/// O que leva minutos: agentes, testes e scripts.
fn execucoes() -> Vec<Comando> {
    vec![
        demora("executar", |p| {
            let (acao, instrucao): (Acao, String) = (p.arg("acao")?, p.arg("instrucao")?);
            let titulo = format!("{} · {}", equipe::perfil(acao.papel()).nome, acao.id().replace('_', " "));
            Trabalho::de_agente(p, &titulo, move |o, a| fluxo::executar(&o.projeto, &o.dir, &o.task_id, acao, &instrucao, a))
        }),
        demora("seguir_sozinho", |p| Trabalho::de_agente(p, "Piloto automático", |o, a| fluxo::seguir_sozinho(&o.projeto, &o.dir, &o.task_id, a))),
        demora("rodar_verificacao", |p| Trabalho::novo(p, "Verificação", |o, a| fluxo::rodar_verificacao(&o.projeto, &o.task_id, a))),
        demora("rodar_scripts_qa", |p| {
            // Sem um critério, todos.
            let criterio = p.arg::<Option<String>>("criterio_id")?.unwrap_or_default();
            Trabalho::novo(p, "Scripts do QA", move |o, a| fluxo::rodar_scripts_qa(&o.projeto, &o.task_id, &criterio, a))
        }),
        demora("rodar_script", |p| {
            let (nome, valores, simular): (String, _, _) = (p.arg("nome")?, p.arg("valores")?, p.arg("simular")?);
            Trabalho::novo(p, "Script da task", move |o, a| fluxo::rodar_script(&o.projeto, &o.task_id, &nome, &valores, simular, a))
        }),
        // Preparar a pasta (`npm ci`) pode demorar.
        demora("criar_copia", |p| {
            let nome: String = p.arg("nome")?;
            Trabalho::novo(p, "Cópia do código", move |o, a| fluxo::criar_copia(&o.projeto, &o.task_id, &nome, a))
        })
        .so_no_pc(DO_CODIGO),
    ]
}
