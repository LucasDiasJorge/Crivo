//! Do Planejar ao Implementar: o plano cobre tudo, o código existe, os testes do projeto
//! passam nele e a Constituição foi respeitada?

use super::*;

pub(super) fn gate_planejar(task: &Task, spec: &Spec, fatos: &Fatos) -> Vec<Checagem> {
    let plano = spec.texto_da_secao(spec::PLANO);
    let mut c = vec![bloqueia("Plano escrito", !plano.is_empty(), "Preencha `## Plano` (ou peça ao Planejador).")];

    let sem_teste = criterios_com(spec, |k| !plano.contains(&k.id));
    c.push(bloqueia("Todo critério tem como ser testado no plano", sem_teste.is_empty(), format!("O plano não cita: {sem_teste}. Diga como cada um será verificado.")));

    if !task.projetos.is_empty() {
        c.push(aviso(
            "O plano cobre todos os projetos da task",
            fatos.projetos_fora_do_plano.is_empty(),
            format!("O plano não cita: {}. Diga o que muda em cada um e os contratos entre eles.", fatos.projetos_fora_do_plano.join(", ")),
        ));
    }

    c.push(bloqueia("Plano aprovado por você", task.plano_aprovado, "Leia o plano e marque \"Aprovar plano\"."));
    c
}

pub(super) fn gate_implementar(task: &Task, config: &ConfigProjeto) -> Vec<Checagem> {
    let mut c = Vec::new();

    if config.provas().is_empty() {
        c.push(aviso("Comando de teste configurado", false, "Sem comando de teste, nada prova que o código compila. Configure em Projeto."));
    }

    c.push(aviso(
        "Implementação registrada",
        task.implementacao.is_some(),
        "O Desenvolvedor ainda não rodou. Se você implementou à mão, tudo bem: siga pela verificação.",
    ));
    if let Some(i) = task.implementacao.as_ref().filter(|i| i.da_branch && !i.pendencias.is_empty()) {
        c.push(aviso("O código da branch cumpre todos os critérios", false, format!("Falta: {}.", juntar(i.pendencias.iter()))));
    }
    c
}

/// Os testes do projeto passaram, e no código de agora?
pub(super) fn gate_verificacao(task: &Task, config: &ConfigProjeto, fatos: &Fatos) -> Vec<Checagem> {
    if config.provas().is_empty() {
        return Vec::new();
    }
    let Some(v) = &task.verificacao else {
        return vec![bloqueia(VERIFICACAO, false, "Clique em \"Rodar verificação\".")];
    };
    let problema = match mudou_depois(Conferencia::Verificacao, &v.em, task, fatos) {
        Some(arquivos) if arquivos.is_empty() => "O código mudou depois da verificação: rode de novo.".to_string(),
        Some(arquivos) => format!("Mudou depois da verificação: {arquivos}. Rode de novo."),
        None if !v.ok && !v.partes.is_empty() => {
            format!("Não passou: {}.", juntar(v.partes.iter().filter(|p| !p.ok).map(|p| &p.nome)))
        }
        None if !v.ok => {
            let codigo = v.codigo_saida.map_or_else(|| "?".to_string(), |c| c.to_string());
            format!("`{}` falhou (código de saída: {codigo}).", v.comando)
        }
        None => String::new(),
    };
    let mut c = vec![bloqueia(VERIFICACAO, problema.is_empty(), problema)];
    if let (true, Some(arquivos)) = (c[0].ok, mudou_durante(Conferencia::Verificacao, fatos)) {
        c.push(aviso("Nada mudou durante a verificação", false, format!("Mudou enquanto ela rodava: {arquivos}. Se foi você, rode de novo.")));
    }
    c
}

pub(super) fn gate_constituicao(f: &Fatos) -> Vec<Checagem> {
    let mut c = Vec::new();
    // Só aparecem quando há o que dizer: a maioria das tasks não tem migração nem API.
    if !f.migracoes_destrutivas.is_empty() {
        c.push(bloqueia(
            "Nenhuma migração apaga dados",
            false,
            format!("Confira antes de seguir: {}. Se é isso mesmo, clique em \"Não travar…\" e diga por quê.", alguns(&f.migracoes_destrutivas)),
        ));
    }
    if !f.quebras_do_contrato.is_empty() {
        c.push(bloqueia(
            "O contrato da API continua compatível",
            false,
            format!("Quebra quem já usa a API: {}. Se é isso mesmo, clique em \"Não travar…\" e diga por quê.", alguns(&f.quebras_do_contrato)),
        ));
    }
    if let Some(erro) = &f.contrato_ilegivel {
        c.push(aviso("O contrato da API foi comparado", false, format!("Não deu para comparar: {erro}.")));
    }
    c.extend([
        bloqueia(
            "Constituição F4: nenhum arquivo protegido alterado",
            f.protegidos_alterados.is_empty(),
            format!("Alterados: {}. Desfaça a mudança (o Git é seu) ou tire o padrão da Constituição.", f.protegidos_alterados.join(", ")),
        ),
        bloqueia(
            "Constituição F3: nenhum segredo no código",
            f.segredos_no_codigo.is_empty(),
            format!("O valor de {} aparece no código da task. Troque pela variável de ambiente.", f.segredos_no_codigo.join(", ")),
        ),
    ]);
    c
}
