//! As suas decisões durante a task: propostas, achados, pendências, intervenções e
//! respostas às perguntas dos agentes.

use std::path::Path;

use super::{gravar, progresso, visao, VisaoTask};
use crate::erro::Resultado;
use crate::modelo::{agora, AjusteCriterio, DecisaoAchado, Nota, Proposta, RespostaPergunta, SituacaoPergunta, Task, TipoPendencia};
use crate::{armazem, gates, regra, spec};

/// Aplica a proposta de spec, de plano ou de progresso.
pub fn aplicar_proposta(projeto: &Path, id: &str) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    match task.proposta.take() {
        Some(Proposta::Spec { texto, .. }) => {
            // A proposta foi escrita antes de algumas respostas: elas não se perdem.
            armazem::gravar_spec(projeto, id, &com_respostas(&texto, &task))?;
            task.registrar("Spec proposta aplicada.");
        }
        Some(Proposta::Plano { texto }) => {
            let atual = armazem::ler_spec(projeto, id)?;
            armazem::gravar_spec(projeto, id, &spec::substituir_secao(&atual, "Plano", &texto))?;
            task.plano_aprovado = false;
            task.registrar("Plano proposto aplicado (aguarda sua aprovação).");
        }
        Some(Proposta::Progresso(p)) => progresso::aplicar(projeto, &mut task, p)?,
        Some(p @ Proposta::Memoria { .. }) => {
            task.proposta = Some(p); // devolve: a memória é gravada por gravar_memoria
            return Err(regra!("Revise os itens e use \"Gravar na memória\"."));
        }
        None => return Err(regra!("Não há proposta para aplicar.")),
    }
    gravar(projeto, task)
}

pub fn descartar_proposta(projeto: &Path, id: &str) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    if task.proposta.take().is_some() {
        task.registrar("Proposta descartada.");
        armazem::gravar_task(projeto, &task)?;
    }
    visao(projeto, task)
}

/// Aceitar ou descartar um achado da última revisão. Descartar exige motivo.
pub fn decidir_achado(projeto: &Path, id: &str, achado_id: &str, decisao: DecisaoAchado, motivo: &str, tipo: TipoPendencia) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    if task.revisoes.is_empty() {
        return Err(regra!("Não há revisão."));
    }
    let achado = task.ultimo_achado(achado_id).ok_or_else(|| regra!("Achado {achado_id} não está na última revisão."))?;
    let motivo = motivo.trim();
    match decisao {
        DecisaoAchado::Descartado if motivo.is_empty() => return Err(regra!("Diga por que o achado {achado_id} não vale (fica registrado e o Revisor não repete).")),
        DecisaoAchado::Adiado if motivo.is_empty() => return Err(regra!("Diga do que o achado {achado_id} depende.")),
        _ => {}
    }
    let antes = achado.decisao;
    achado.decisao = decisao;
    achado.motivo_descarte = if matches!(decisao, DecisaoAchado::Descartado | DecisaoAchado::Adiado) { motivo.to_string() } else { String::new() };
    match decisao {
        DecisaoAchado::Descartado => task.registrar(format!("Achado {achado_id} descartado: {motivo}")),
        DecisaoAchado::Corrigido => task.registrar(format!("Achado {achado_id} corrigido à mão.")),
        DecisaoAchado::Adiado => {
            let p = task.nova_pendencia(tipo, motivo, achado_id);
            task.registrar(format!("Achado {achado_id} adiado como pendência {p}: {motivo}"));
        }
        _ => {}
    }
    if antes == DecisaoAchado::Adiado && decisao != DecisaoAchado::Adiado {
        task.encerrar_pendencias(achado_id, "decisão desfeita");
    }
    gravar(projeto, task)
}

/// Sua dica para a correção de um achado (`R1-03`) ou critério (`CA-02`):
/// vai junto para o Desenvolvedor.
pub fn orientar(projeto: &Path, id: &str, item_id: &str, texto: &str) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    if let Some(a) = task.ultimo_achado(item_id) {
        a.orientacao = texto.trim().into();
    } else if let Some(r) = task.ultimo_resultado(item_id) {
        r.orientacao = texto.trim().into();
    } else {
        return Err(regra!("{item_id} não está na última revisão nem no último QA."));
    }
    gravar(projeto, task)
}

/// Deixa uma checagem do gate (pela descrição) como pendência: ela deixa de
/// travar a etapa atual.
pub fn adiar_checagem(projeto: &Path, id: &str, descricao: &str, tipo: TipoPendencia, texto: &str) -> Resultado<VisaoTask> {
    if texto.trim().is_empty() {
        return Err(regra!("Diga do que \"{descricao}\" depende."));
    }
    let mut task = armazem::ler_task(projeto, id)?;
    let p = task.nova_pendencia(tipo, texto, &gates::referencia_checagem(descricao));
    task.registrar(format!("\"{descricao}\" virou a pendência {p}: {}", texto.trim()));
    gravar(projeto, task)
}

/// Uma pendência avulsa (não ligada a nenhum item): só fica registrada.
pub fn nova_pendencia(projeto: &Path, id: &str, tipo: TipoPendencia, texto: &str) -> Resultado<VisaoTask> {
    if texto.trim().is_empty() {
        return Err(regra!("Descreva a pendência."));
    }
    let mut task = armazem::ler_task(projeto, id)?;
    let p = task.nova_pendencia(tipo, texto, "");
    task.registrar(format!("Pendência {p}: {}", texto.trim()));
    gravar(projeto, task)
}

/// Resolve uma pendência. O item que ela segurava volta a valer: o achado
/// volta para decidir, o critério volta a precisar de correção (ou reteste) e
/// a checagem do gate volta a travar até passar.
pub fn resolver_pendencia(projeto: &Path, id: &str, pendencia_id: &str, resolucao: &str) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    let resolucao = resolucao.trim();
    let p = task.pendencias.iter_mut().find(|p| p.id == pendencia_id && p.aberta()).ok_or_else(|| regra!("A pendência {pendencia_id} não está aberta."))?;
    p.resolvida_em = Some(agora());
    p.resolucao = resolucao.to_string();
    let refere = p.refere.clone();
    if let Some(a) = task.ultimo_achado(&refere).filter(|a| a.decisao == DecisaoAchado::Adiado) {
        a.decisao = DecisaoAchado::Pendente;
    }
    if let Some(r) = task.ultimo_resultado(&refere).filter(|r| r.ajuste == AjusteCriterio::Adiado) {
        r.ajuste = AjusteCriterio::Nenhum;
    }
    let como = if resolucao.is_empty() { ".".to_string() } else { format!(": {resolucao}") };
    task.registrar(format!("Pendência {pendencia_id} resolvida{como}"));
    gravar(projeto, task)
}

/// Uma intervenção sua no meio da etapa (mudança de negócio ou de rumo).
/// Vira uma nota ativa (vai no prompt de todos, acima do plano) e, se
/// `na_spec`, também uma linha na seção "Mudanças durante a task" da spec.
pub fn intervir(projeto: &Path, id: &str, texto: &str, na_spec: bool) -> Resultado<VisaoTask> {
    let texto = texto.trim();
    if texto.is_empty() {
        return Err(regra!("Escreva a intervenção."));
    }
    let mut task = armazem::ler_task(projeto, id)?;
    let nota_id = format!("N{}", task.notas.len() + 1);
    if na_spec {
        let spec_md = armazem::ler_spec(projeto, id)?;
        let linha = format!("- {} ({}): {texto}", &agora()[..10], task.etapa.nome());
        let analisada = spec::analisar(&spec_md);
        let atual = analisada.texto_da_secao("mudanças durante a task");
        let novo = if atual.trim().is_empty() { linha } else { format!("{}\n{linha}", atual.trim_end()) };
        armazem::gravar_spec(projeto, id, &spec::substituir_secao(&spec_md, "Mudanças durante a task", &novo))?;
    }
    task.notas.push(Nota { id: nota_id.clone(), em: agora(), etapa: task.etapa, texto: texto.to_string(), na_spec, ativa: true });
    task.registrar(format!("Intervenção {nota_id}{}: {texto}", if na_spec { " (também na spec)" } else { "" }));
    gravar(projeto, task)
}

/// Tira uma intervenção dos próximos prompts (ela fica no histórico).
pub fn desativar_nota(projeto: &Path, id: &str, nota_id: &str) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    let n = task.notas.iter_mut().find(|n| n.id == nota_id).ok_or_else(|| regra!("A intervenção {nota_id} não existe."))?;
    n.ativa = false;
    task.registrar(format!("Intervenção {nota_id} desativada."));
    gravar(projeto, task)
}

/// Suas respostas às perguntas dos agentes (várias de uma vez). Cada uma vai para
/// a spec (como `[x]` em "Perguntas em aberto") e para o prompt de todos.
/// Responder de novo troca a resposta.
pub fn responder_perguntas(projeto: &Path, id: &str, respostas: &[RespostaPergunta]) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    // Confere todas antes de mudar qualquer uma.
    for r in respostas {
        if !task.perguntas.iter().any(|p| p.id == r.id) {
            return Err(regra!("A pergunta {} não existe nesta task.", r.id));
        }
        if !r.delegar && r.resposta.trim().is_empty() {
            return Err(regra!("Escreva a resposta de {} ou deixe o agente decidir.", r.id));
        }
    }
    for r in respostas {
        if let Some(p) = task.perguntas.iter_mut().find(|p| p.id == r.id) {
            p.situacao = if r.delegar { SituacaoPergunta::Delegada } else { SituacaoPergunta::Respondida };
            p.resposta = if r.delegar { String::new() } else { r.resposta.trim().to_string() };
            p.respondida_em = Some(agora());
        }
        task.registrar(if r.delegar { format!("{}: você deixou o agente decidir.", r.id) } else { format!("{} respondida: {}", r.id, r.resposta.trim()) });
    }
    let spec_md = armazem::ler_spec(projeto, id)?;
    let nova = com_respostas(&spec_md, &task);
    if nova != spec_md {
        armazem::gravar_spec(projeto, id, &nova)?;
    }
    gravar(projeto, task)
}

/// A spec com todas as perguntas já respondidas anotadas em "Perguntas em aberto".
pub(super) fn com_respostas(spec_md: &str, task: &Task) -> String {
    task.perguntas
        .iter()
        .filter(|p| !p.aberta())
        .fold(spec_md.to_string(), |md, p| spec::anotar_resposta(&md, &p.texto, p.resposta_escrita()))
}

#[cfg(test)]
mod testes {
    use crate::fluxo::apoio::*;

    #[test]
    fn responder_perguntas_libera_o_gate_e_fica_na_spec_mesmo_com_proposta_antiga() {
        let p = ProjetoTeste::novo("perguntas");
        let id = criar_task(&p.0, "Exportar pedidos").unwrap().task.id;
        salvar_spec(&p.0, &id, "# Exportar\n\n## Objetivo\nExportar.\n\n## Critérios de aceite\n- CA-01: Dado um pedido, quando exporto, então baixa o arquivo\n").unwrap();
        // O Especificador respondeu: uma proposta e duas perguntas.
        let mut t = p.task(&id);
        t.nova_pergunta(Papel::Especificador, "Em que formato?", "muda a biblioteca", vec!["CSV".into(), "Excel".into()]);
        t.nova_pergunta(Papel::Especificador, "Quem pode exportar?", "", vec![]);
        t.proposta = Some(Proposta::Spec { texto: "# Exportar pedidos\n\n## Objetivo\nBaixar os pedidos.\n\n## Critérios de aceite\n- CA-01: Dado um pedido, quando exporto, então baixa o arquivo\n".into(), mudancas: vec![] });
        armazem::gravar_task(&p.0, &t).unwrap();
        assert!(!abrir_task(&p.0, &id).unwrap().gate.passou, "espera as respostas");

        let r = |id: &str, resposta: &str, delegar| RespostaPergunta { id: id.into(), resposta: resposta.into(), delegar };
        assert!(responder_perguntas(&p.0, &id, &[r("Q1", "CSV", false), r("Q2", "  ", false)]).is_err(), "resposta vazia");
        assert_eq!(p.task(&id).perguntas_abertas(), 2, "uma inválida: nenhuma muda");
        assert!(responder_perguntas(&p.0, &id, &[r("Q9", "x", false)]).is_err());

        let v = responder_perguntas(&p.0, &id, &[r("Q1", "CSV", false), r("Q2", "", true)]).unwrap();
        assert!(v.gate.passou, "{:?}", v.gate.checagens);
        assert!(v.spec_md.contains("- [x] Em que formato? → CSV\n- [x] Quem pode exportar? → a critério do agente"));

        // Aplicar a proposta (escrita antes das respostas) não as perde.
        let v = aplicar_proposta(&p.0, &id).unwrap();
        assert!(v.spec_md.contains("Baixar os pedidos.") && v.spec_md.contains("Em que formato? → CSV"));
        // Mudar de ideia troca a resposta, na mesma linha.
        let v = responder_perguntas(&p.0, &id, &[r("Q1", "Excel", false)]).unwrap();
        assert!(v.spec_md.contains("Em que formato? → Excel") && !v.spec_md.contains("→ CSV"));
    }

    #[test]
    fn intervencao_vai_para_a_spec_e_para_o_prompt() {
        let p = ProjetoTeste::novo("intervir");
        let id = criar_task(&p.0, "X").unwrap().task.id;
        let v = intervir(&p.0, &id, "O desconto agora é 15%, não 10%.", true).unwrap();
        assert_eq!(v.task.notas[0].id, "N1");
        assert!(v.spec_md.contains("## Mudanças durante a task"));
        assert!(v.spec_md.contains("O desconto agora é 15%"));
        let v = intervir(&p.0, &id, "Use a lib de datas que já existe.", false).unwrap();
        assert_eq!(v.spec_md.matches("Mudanças durante a task").count(), 1, "só a primeira foi para a spec");

        let task = p.task(&id);
        let spec_md = armazem::ler_spec(&p.0, &id).unwrap();
        let s = spec::analisar(&spec_md);
        let config = ConfigProjeto::default();
        let ctx = Contexto { task: &task, spec_md: &spec_md, spec: &s, config: &config, decisoes: "", diff: None, instrucao: "", variaveis: &[], dados: &[], anexos: &[], projetos: "", regras_de_negocio: "", qa_rodando: "", scripts: "", tipos_de_erro: &[] };
        let m = prompts::mensagem(Acao::Especificar, &ctx);
        assert!(m.contains("[N2] Use a lib de datas"));

        desativar_nota(&p.0, &id, "N2").unwrap();
        let task = p.task(&id);
        let ctx = Contexto { task: &task, ..ctx };
        assert!(!prompts::mensagem(Acao::Especificar, &ctx).contains("[N2]"));
    }
}
