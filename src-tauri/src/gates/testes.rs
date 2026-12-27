use super::especificar::contem_palavra;
use super::*;
use crate::modelo::{Achado, ResultadoCriterio, Revisao, RodadaQa, Verificacao};

fn spec_boa() -> Spec {
    spec::analisar(
        "# T\n## Objetivo\nFazer X.\n## Critérios de aceite\n- CA-01: Dado A, quando B, então C acontece\n## Fora do escopo\n- Y\n## Perguntas em aberto\n## Plano\nTestar CA-01 com teste unitário.\n",
    )
}

fn task_em(etapa: Etapa) -> Task {
    Task { id: "001-t".into(), etapa, ..Default::default() }
}

#[test]
fn task_pequena_nao_cobra_fora_do_escopo_mas_avisa_quando_cresce() {
    let spec_com = |n: usize| {
        let criterios: String = (1..=n).map(|i| format!("- CA-{i:02}: Dado A, quando B, então C acontece\n")).collect();
        spec::analisar(&format!("# T\n## Objetivo\nTrocar o texto.\n## Critérios de aceite\n{criterios}"))
    };
    let gate = |spec: &Spec, pequena| avaliar(&Task { pequena, ..task_em(Etapa::Especificar) }, spec, &ConfigProjeto::default(), &Fatos::default());
    assert!(gate(&spec_com(1), true).checagens.iter().all(|c| c.ok));
    assert!(gate(&spec_com(1), false).checagens.iter().any(|c| !c.ok), "a completa pede o fora do escopo");
    let cresceu = gate(&spec_com(4), true);
    assert!(cresceu.passou, "é só um aviso");
    assert!(cresceu.checagens.iter().any(|c| !c.ok && c.detalhe.contains("4 critérios")));
}

#[test]
fn spec_completa_passa() {
    let g = avaliar(&task_em(Etapa::Especificar), &spec_boa(), &ConfigProjeto::default(), &Fatos::default());
    assert!(g.passou, "{:?}", g.checagens);
    assert!(g.checagens.iter().all(|c| c.ok));
}

#[test]
fn spec_vazia_bloqueia() {
    let g = avaliar(&task_em(Etapa::Especificar), &spec::analisar("# T\n"), &ConfigProjeto::default(), &Fatos::default());
    assert!(!g.passou);
}

#[test]
fn termo_vago_so_avisa() {
    let s = spec::analisar("## Objetivo\nx\n## Critérios de aceite\n- CA-01: Dado A, então a tela abre rápido\n## Fora do escopo\n- y\n");
    let g = avaliar(&task_em(Etapa::Especificar), &s, &ConfigProjeto::default(), &Fatos::default());
    assert!(g.passou);
    let vago = g.checagens.iter().find(|c| c.descricao.contains("vagos")).unwrap();
    assert!(!vago.ok);
    assert!(vago.detalhe.contains("CA-01"));
}

#[test]
fn palavra_inteira_nao_confunde_melhoria_com_melhor() {
    assert!(contem_palavra("ficou melhor assim", "melhor"));
    assert!(!contem_palavra("melhoria de busca", "melhor"));
}

#[test]
fn pergunta_de_agente_sem_resposta_bloqueia_em_qualquer_etapa() {
    let mut t = task_em(Etapa::Especificar);
    t.nova_pergunta(crate::modelo::Papel::Entrevistador, "Vale para o app também?", "", vec![]);
    let aberta = |t: &Task| avaliar(t, &spec_boa(), &ConfigProjeto::default(), &Fatos::default());
    assert!(!aberta(&t).passou);
    t.etapa = Etapa::Planejar;
    t.plano_aprovado = true;
    assert!(!aberta(&t).passou, "a pergunta segue com a task");
    t.perguntas[0].situacao = crate::modelo::SituacaoPergunta::Delegada;
    assert!(aberta(&t).passou, "deixar o agente decidir também resolve");
}

#[test]
fn plano_sem_aprovacao_bloqueia() {
    let mut t = task_em(Etapa::Planejar);
    assert!(!avaliar(&t, &spec_boa(), &ConfigProjeto::default(), &Fatos::default()).passou);
    t.plano_aprovado = true;
    assert!(avaliar(&t, &spec_boa(), &ConfigProjeto::default(), &Fatos::default()).passou);
}

#[test]
fn verificacao_velha_bloqueia() {
    let config = ConfigProjeto { comando_teste: "cargo test".into(), ..Default::default() };
    let mut t = task_em(Etapa::Implementar);
    t.verificacao = Some(Verificacao { ok: true, em: "2026-01-01T10:00:00-03:00".into(), ..Default::default() });
    t.codigo_alterado_em = Some("2026-01-01T11:00:00-03:00".into());
    assert!(!avaliar(&t, &spec_boa(), &config, &Fatos::default()).passou);
    t.codigo_alterado_em = Some("2026-01-01T09:00:00-03:00".into());
    assert!(avaliar(&t, &spec_boa(), &config, &Fatos::default()).passou);
}

fn achado(sev: Severidade, decisao: DecisaoAchado) -> Achado {
    Achado {
        id: "R1-01".into(),
        severidade: sev,
        arquivo: "a.rs".into(),
        linha: Some(1),
        problema: "p".into(),
        cenario: "c".into(),
        sugestao: "s".into(),
        regra: String::new(),
        tipo: String::new(),
        licao: String::new(),
        decisao,
        motivo_descarte: String::new(),
        orientacao: String::new(),
    }
}

#[test]
fn achado_bloqueante_descartado_libera() {
    let mut t = task_em(Etapa::Revisar);
    t.revisoes.push(Revisao { rodada: 1, em: "x".into(), nota: 8.0, resumo: String::new(), achados: vec![achado(Severidade::Bloqueia, DecisaoAchado::Pendente)] });
    assert!(!avaliar(&t, &spec_boa(), &ConfigProjeto::default(), &Fatos::default()).passou);
    t.revisoes[0].achados[0].decisao = DecisaoAchado::Descartado;
    assert!(avaliar(&t, &spec_boa(), &ConfigProjeto::default(), &Fatos::default()).passou);
}

#[test]
fn constituicao_barra_protegido_e_segredo_so_com_codigo() {
    let fatos = Fatos { protegidos_alterados: vec!["Cargo.lock (*.lock)".into()], ..Default::default() };
    // Na especificação não há código: a Constituição não entra no gate.
    let g = avaliar(&task_em(Etapa::Especificar), &spec_boa(), &ConfigProjeto::default(), &fatos);
    assert!(!g.checagens.iter().any(|c| c.descricao.contains("F4")));
    // No QA, entra e bloqueia.
    let mut t = task_em(Etapa::Qa);
    t.qa.push(RodadaQa { rodada: 1, em: "x".into(), resultados: vec![] });
    let g = avaliar(&t, &spec::analisar("## Critérios de aceite\n"), &ConfigProjeto::default(), &fatos);
    let f4 = g.checagens.iter().find(|c| c.descricao.contains("F4")).unwrap();
    assert!(!f4.ok && f4.detalhe.contains("Cargo.lock"));
    assert!(!g.passou);
}

#[test]
fn qa_com_falha_bloqueia() {
    let mut t = task_em(Etapa::Qa);
    let r = ResultadoCriterio {
        id: "CA-01".into(),
        criterio: "c".into(),
        status: StatusCriterio::Falhou,
        como: "cargo test".into(),
        evidencia: "assert falhou".into(),
        ..Default::default()
    };
    t.qa.push(RodadaQa { rodada: 1, em: "x".into(), resultados: vec![r] });
    assert!(!avaliar(&t, &spec_boa(), &ConfigProjeto::default(), &Fatos::default()).passou);
    t.qa[0].resultados[0].status = StatusCriterio::Passou;
    assert!(avaliar(&t, &spec_boa(), &ConfigProjeto::default(), &Fatos::default()).passou);
    // Uma ressalva não trava: avisa.
    t.qa[0].resultados[0].ressalva = "só no Chrome".into();
    let g = avaliar(&t, &spec_boa(), &ConfigProjeto::default(), &Fatos::default());
    assert!(g.passou && g.checagens.iter().any(|c| !c.ok && c.detalhe.contains("CA-01")), "{:?}", g.checagens);
}

#[test]
fn achado_corrigido_a_mao_ou_adiado_nao_trava() {
    let mut t = task_em(Etapa::Revisar);
    t.revisoes.push(Revisao { rodada: 1, em: "x".into(), nota: 8.0, resumo: String::new(), achados: vec![achado(Severidade::Bloqueia, DecisaoAchado::Aceito)] });
    assert!(!avaliar(&t, &spec_boa(), &ConfigProjeto::default(), &Fatos::default()).passou, "aceito ainda espera correção");
    for d in [DecisaoAchado::Corrigido, DecisaoAchado::Adiado] {
        t.revisoes[0].achados[0].decisao = d;
        assert!(avaliar(&t, &spec_boa(), &ConfigProjeto::default(), &Fatos::default()).passou, "{d:?}");
    }
}

#[test]
fn criterio_conferido_a_mao_precisa_da_sua_prova() {
    let mut t = task_em(Etapa::Qa);
    t.qa.push(RodadaQa {
        rodada: 1,
        em: "x".into(),
        resultados: vec![ResultadoCriterio {
            id: "CA-01".into(),
            criterio: "c".into(),
            status: StatusCriterio::Falhou,
            como: "teste".into(),
            evidencia: "falhou".into(),
            ajuste: AjusteCriterio::ConferidoAMao,
            ..Default::default()
        }],
    });
    let g = avaliar(&t, &spec_boa(), &ConfigProjeto::default(), &Fatos::default());
    assert!(!g.passou, "sem a sua prova, não passa");
    assert!(g.checagens.iter().any(|c| c.descricao == "Toda linha tem evidência" && !c.ok));
    t.qa[0].resultados[0].nota_ajuste = "abri a tela e o total bateu".into();
    assert!(avaliar(&t, &spec_boa(), &ConfigProjeto::default(), &Fatos::default()).passou);
}

#[test]
fn checagem_com_pendencia_vira_aviso_so_na_etapa_dela() {
    let mut t = task_em(Etapa::Implementar);
    let config = ConfigProjeto { comando_teste: "cargo test".into(), ..Default::default() };
    t.verificacao = Some(Verificacao { comando: "cargo test".into(), ok: false, em: "x".into(), ..Default::default() });
    assert!(!avaliar(&t, &spec_boa(), &config, &Fatos::default()).passou);
    let id = t.nova_pendencia(crate::modelo::TipoPendencia::Externa, "API do parceiro fora do ar", &referencia_checagem("Verificação passou"));
    let g = avaliar(&t, &spec_boa(), &config, &Fatos::default());
    let c = g.checagens.iter().find(|c| c.descricao == "Verificação passou").unwrap();
    assert_eq!(c.nivel, Nivel::Aviso);
    assert_eq!(c.pendencia.as_deref(), Some(id.as_str()));
    assert!(g.passou && !g.falta_verificar, "{:?}", g.checagens);
    // A checagem dos testes é a mesma até o QA, e a pendência vale nas três.
    t.etapa = Etapa::Revisar;
    let com_pendencia = |t: &Task| -> Vec<String> { avaliar(t, &spec_boa(), &config, &Fatos::default()).checagens.into_iter().filter(|c| c.pendencia.is_some()).map(|c| c.descricao).collect() };
    assert_eq!(com_pendencia(&t), ["Verificação passou"]);
    // A de outra checagem só vale na etapa em que foi criada.
    t.pendencias.clear();
    t.nova_pendencia(crate::modelo::TipoPendencia::Externa, "Sem Revisor hoje", &referencia_checagem("Code review feito"));
    assert_eq!(com_pendencia(&t), ["Code review feito"]);
    t.pendencias[0].etapa = Etapa::Implementar;
    assert!(com_pendencia(&t).is_empty());
}

/// Uma task conferida em tudo às 10h, com o código mudado às 9h.
fn task_conferida(etapa: Etapa) -> Task {
    let em = || "2026-01-01T10:00:00-03:00".to_string();
    let mut t = task_em(etapa);
    t.codigo_alterado_em = Some("2026-01-01T09:00:00-03:00".into());
    t.verificacao = Some(Verificacao { comando: "cargo test".into(), ok: true, codigo_saida: Some(0), em: em(), ..Default::default() });
    t.revisoes.push(Revisao { rodada: 1, em: em(), nota: 9.0, resumo: String::new(), achados: vec![] });
    t.qa.push(RodadaQa { rodada: 1, em: em(), resultados: vec![] });
    t
}

const DO_CODIGO: [Etapa; 3] = [Etapa::Implementar, Etapa::Revisar, Etapa::Qa];

fn com_testes(t: &Task, fatos: &Fatos) -> Gate {
    let config = ConfigProjeto { comando_teste: "cargo test".into(), ..Default::default() };
    avaliar(t, &spec::analisar("# T\n"), &config, fatos)
}

fn mudou(qual: Conferencia, depois: &[&str], durante: &[&str]) -> (Conferencia, Mudancas) {
    let lista = |l: &[&str]| l.iter().map(|a| a.to_string()).collect();
    (qual, Mudancas { depois: lista(depois), durante: lista(durante) })
}

fn checagem<'a>(g: &'a Gate, descricao: &str) -> &'a Checagem {
    g.checagens.iter().find(|c| c.descricao == descricao).unwrap_or_else(|| panic!("sem \"{descricao}\": {:?}", g.checagens))
}

#[test]
fn testes_do_projeto_valem_do_implementar_ao_qa() {
    for etapa in DO_CODIGO {
        let mut t = task_conferida(etapa);
        let g = com_testes(&t, &Fatos::default());
        assert!(g.passou && !g.falta_verificar, "{etapa:?}: {:?}", g.checagens);
        // Uma correção quebrou os testes.
        t.verificacao.as_mut().unwrap().ok = false;
        t.verificacao.as_mut().unwrap().codigo_saida = Some(101);
        let g = com_testes(&t, &Fatos::default());
        assert!(!g.passou && g.falta_verificar, "{etapa:?}");
        assert_eq!(checagem(&g, VERIFICACAO).detalhe, "`cargo test` falhou (código de saída: 101).");
        // Ou ninguém rodou os testes depois dela.
        t.verificacao.as_mut().unwrap().ok = true;
        t.codigo_alterado_em = Some("2026-01-01T11:00:00-03:00".into());
        assert!(com_testes(&t, &Fatos::default()).falta_verificar);
        t.verificacao = None;
        assert!(com_testes(&t, &Fatos::default()).falta_verificar);
        // Sem comando de teste não há o que cobrar.
        let g = avaliar(&t, &spec_boa(), &ConfigProjeto::default(), &Fatos::default());
        assert!(!g.falta_verificar && g.checagens.iter().all(|c| c.descricao != VERIFICACAO));
    }
}

#[test]
fn mudanca_a_mao_derruba_os_testes_e_o_qa_e_so_avisa_da_revisao() {
    let fatos = |arquivos: &[&str]| Fatos { mudancas: [Conferencia::Verificacao, Conferencia::Revisao, Conferencia::Qa].map(|q| mudou(q, arquivos, &[])).into(), ..Default::default() };
    let mudaram = fatos(&["a.rs", "b.rs", "c.rs", "d.rs", "e.rs"]);
    for etapa in DO_CODIGO {
        let g = com_testes(&task_conferida(etapa), &mudaram);
        assert!(!g.passou && g.falta_verificar, "{etapa:?}");
        assert_eq!(checagem(&g, VERIFICACAO).detalhe, "Mudou depois da verificação: a.rs, b.rs, c.rs (+2). Rode de novo.");
        assert_eq!((g.verificacao_velha, g.qa_velho), (true, etapa == Etapa::Qa));
    }
    // Em Revisar: a mudança sua avisa; a do Desenvolvedor pede outra revisão.
    let mut t = task_conferida(Etapa::Revisar);
    let revisao = |t: &Task, f: &Fatos| checagem(&com_testes(t, f), "Revisão depois da última mudança").clone();
    assert_eq!((revisao(&t, &mudaram).ok, revisao(&t, &mudaram).nivel), (false, Nivel::Aviso));
    t.codigo_alterado_em = Some("2026-01-01T11:00:00-03:00".into());
    assert_eq!((revisao(&t, &mudaram).ok, revisao(&t, &mudaram).nivel), (false, Nivel::Bloqueia));
    // Pelo conteúdo, nada mudou (a correção foi desfeita): a data não importa.
    assert!(revisao(&t, &fatos(&[])).ok && !com_testes(&t, &fatos(&[])).falta_verificar);
    // No QA: trava, e a revisão antiga aparece como aviso.
    let g = com_testes(&task_conferida(Etapa::Qa), &mudaram);
    let qa = checagem(&g, "QA depois da última mudança");
    assert_eq!((qa.ok, qa.nivel, qa.detalhe.as_str()), (false, Nivel::Bloqueia, "Mudou depois do QA: a.rs, b.rs, c.rs (+2). Rode o QA de novo."));
    assert_eq!(checagem(&g, "Revisão ainda vale").nivel, Nivel::Aviso);
}

#[test]
fn mudanca_durante_a_conferencia_so_avisa() {
    let fatos = Fatos { mudancas: [mudou(Conferencia::Verificacao, &[], &["a.rs"]), mudou(Conferencia::Qa, &[], &["b.rs"])].into(), ..Default::default() };
    let g = com_testes(&task_conferida(Etapa::Qa), &fatos);
    assert!(g.passou && !g.falta_verificar && !g.verificacao_velha && !g.qa_velho, "{:?}", g.checagens);
    assert!(checagem(&g, "Nada mudou durante a verificação").detalhe.contains("a.rs"));
    assert!(checagem(&g, "Nada mudou durante o QA").detalhe.contains("b.rs"));
    // Sem nada para avisar, a linha nem aparece.
    assert!(com_testes(&task_conferida(Etapa::Qa), &Fatos::default()).checagens.iter().all(|c| !c.descricao.starts_with("Nada mudou")));
}
