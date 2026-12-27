//! Revisar: o code review limpo e com nota mínima?

use super::*;
use crate::modelo::Achado;

pub(super) fn gate_revisar(task: &Task, config: &ConfigProjeto, fatos: &Fatos) -> Vec<Checagem> {
    let Some(ultima) = task.revisoes.last() else {
        return vec![bloqueia("Code review feito", false, "Peça a revisão ao Revisor.")];
    };
    let mut c = vec![bloqueia("Code review feito", true, "")];

    // Descartado, corrigido à mão ou adiado (pendência) não travam mais.
    let trava = |a: &&Achado| a.severidade == Severidade::Bloqueia && matches!(a.decisao, DecisaoAchado::Pendente | DecisaoAchado::Aceito);
    let bloqueantes = juntar(ultima.achados.iter().filter(trava).map(|a| &a.id));
    c.push(bloqueia(
        "Nenhum achado que bloqueia",
        bloqueantes.is_empty(),
        format!("Em aberto: {bloqueantes}. Corrija, marque como corrigido, descarte com motivo ou adie como pendência."),
    ));

    let aceitos = ultima.achados.iter().filter(|a| a.decisao == DecisaoAchado::Aceito).count();
    c.push(bloqueia(
        "Achados aceitos já corrigidos",
        aceitos == 0,
        format!("{aceitos} achado(s) aceito(s) esperando correção: \"Corrigir aceitos\" e revise de novo."),
    ));

    c.push(bloqueia(
        "Nota mínima",
        ultima.nota >= config.nota_minima,
        format!("Nota {:.1}, mínima {:.1}.", ultima.nota, config.nota_minima),
    ));

    let pendentes = ultima.achados.iter().filter(|a| a.decisao == DecisaoAchado::Pendente && a.severidade != Severidade::Bloqueia).count();
    c.push(aviso("Todo achado decidido", pendentes == 0, format!("{pendentes} achado(s) sem decisão (aceitar ou descartar).")));

    // O que o Desenvolvedor mudou pede outra revisão. O que você mudou à mão só avisa:
    // corrigir um achado à mão é uma saída que este mesmo gate oferece, e exigir outra
    // revisão a cada ajuste seu custaria uma execução de IA.
    let pelo_agente = task.codigo_alterado_em.as_ref().is_some_and(|alterado| ultima.em < *alterado);
    const EM_DIA: &str = "Revisão depois da última mudança";
    c.push(match mudou_depois(Conferencia::Revisao, &ultima.em, task, fatos) {
        None => bloqueia(EM_DIA, true, ""),
        Some(arquivos) if arquivos.is_empty() => bloqueia(EM_DIA, false, "O código mudou depois da revisão: revise de novo."),
        Some(arquivos) if pelo_agente => bloqueia(EM_DIA, false, format!("Mudou depois da revisão: {arquivos}. Revise de novo.")),
        Some(arquivos) => aviso(EM_DIA, false, format!("Você mudou depois da revisão: {arquivos}. Se foi mais que um ajuste, revise de novo.")),
    });
    c
}
