//! QA: todo critério testado e aprovado, no código atual?

use super::*;

pub(super) fn gate_qa(task: &Task, spec: &Spec, fatos: &Fatos) -> Vec<Checagem> {
    let Some(ultima) = task.qa.last() else {
        return vec![bloqueia("QA rodou", false, "Peça ao QA para testar os critérios.")];
    };
    let mut c = vec![bloqueia("QA rodou", true, "")];

    let faltando = criterios_com(spec, |k| !ultima.resultados.iter().any(|r| r.id == k.id));
    c.push(bloqueia("Todos os critérios testados", faltando.is_empty(), format!("Sem resultado: {faltando}.")));

    let ids = |quais: &dyn Fn(&ResultadoCriterio) -> bool| juntar(ultima.resultados.iter().filter(|r| quais(r)).map(|r| &r.id));
    // Conferido à mão ou adiado (pendência) não travam mais.
    let falharam = ids(&|r| r.precisa_correcao() && r.status == StatusCriterio::Falhou);
    let sem_teste = ids(&|r| r.precisa_correcao() && r.status != StatusCriterio::Falhou);
    // Uma frase inteira por caso (e não "CA-02 (falhou)"): assim a tela consegue
    // traduzir o detalhe pelo modelo da frase (veja `traduzir` em src/i18n.ts).
    let detalhe = match (falharam.is_empty(), sem_teste.is_empty()) {
        (true, true) => String::new(),
        (false, true) => format!("Falharam: {falharam}."),
        (true, false) => format!("Não testados: {sem_teste}."),
        (false, false) => format!("Falharam: {falharam}. Não testados: {sem_teste}."),
    };
    c.push(bloqueia("Todos os critérios passaram", detalhe.is_empty(), detalhe));

    // Com um ajuste seu, a prova (ou o motivo) é sua.
    let sem_prova = ids(&|r| if r.ajuste == AjusteCriterio::Nenhum { &r.evidencia } else { &r.nota_ajuste }.trim().is_empty());
    c.push(bloqueia("Toda linha tem evidência", sem_prova.is_empty(), format!("Sem evidência: {sem_prova}.")));

    let com_ressalva = ids(&|r| r.passou() && !r.ressalva.is_empty());
    if !com_ressalva.is_empty() {
        c.push(aviso("Critérios sem ressalva", false, format!("Com ressalva: {com_ressalva}. Vai junto na descrição do PR.")));
    }

    let mudou = mudou_depois(Conferencia::Qa, &ultima.em, task, fatos);
    c.push(bloqueia(
        "QA depois da última mudança",
        mudou.is_none(),
        match &mudou {
            Some(arquivos) if !arquivos.is_empty() => format!("Mudou depois do QA: {arquivos}. Rode o QA de novo."),
            _ => "O código mudou depois do QA: rode o QA de novo.".to_string(),
        },
    ));
    if let (None, Some(arquivos)) = (mudou, mudou_durante(Conferencia::Qa, fatos)) {
        c.push(aviso("Nada mudou durante o QA", false, format!("Mudou enquanto ele rodava: {arquivos}. Se foi você, rode o QA de novo.")));
    }

    let abertas = juntar(task.pendencias.iter().filter(|p| p.aberta()).map(|p| &p.id));
    c.push(aviso("Sem pendências em aberto", abertas.is_empty(), format!("{abertas}: seguem na descrição do PR.")));

    let mudou = task.revisoes.last().and_then(|r| mudou_depois(Conferencia::Revisao, &r.em, task, fatos));
    c.push(aviso(
        "Revisão ainda vale",
        mudou.is_none(),
        match &mudou {
            Some(arquivos) if !arquivos.is_empty() => format!("Mudou depois do code review: {arquivos}. Considere revisar de novo."),
            _ => "Houve correção depois do code review. Considere revisar de novo.".to_string(),
        },
    ));
    c
}
