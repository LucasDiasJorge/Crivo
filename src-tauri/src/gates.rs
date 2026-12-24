//! Gates de qualidade: o que precisa ser verdade para sair de cada etapa.
//!
//! Tudo aqui é determinístico e local: nenhuma checagem chama a IA. Validar não
//! custa token, e o mesmo estado sempre dá o mesmo resultado.
//!
//! Cada gate é uma lista de `Checagem`. As de nível `Bloqueia` impedem o avanço
//! (a não ser que o dev avance com justificativa, que fica no histórico); as de
//! nível `Aviso` só chamam a atenção.
//!
//! Para criar uma checagem nova: escreva-a na função `gate_<etapa>` e um teste
//! no fim do arquivo. Não precisa mexer em mais nada: o front mostra a lista.

use serde::Serialize;

use crate::modelo::{AjusteCriterio, ConfigProjeto, DecisaoAchado, Etapa, ResultadoCriterio, Severidade, StatusCriterio, Task};
use crate::spec::{self, Spec};

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Nivel {
    Bloqueia,
    Aviso,
}

#[derive(Serialize, Clone, Debug)]
pub struct Checagem {
    pub descricao: String,
    pub ok: bool,
    pub nivel: Nivel,
    /// O que falta, quando `ok` é `false`.
    pub detalhe: String,
    /// A pendência que deixou esta checagem de travar (ela vira aviso).
    pub pendencia: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct Gate {
    pub etapa: Etapa,
    /// `true` quando nenhuma checagem `Bloqueia` falhou.
    pub passou: bool,
    pub checagens: Vec<Checagem>,
}

/// Palavras que deixam um critério impossível de testar. Use números e fatos.
pub const TERMOS_VAGOS: &[&str] = &[
    "rapido", "facil", "intuitivo", "adequado", "amigavel", "otimizado", "melhor",
    "bonito", "simples", "etc", "e afins", "user-friendly", "eficiente", "robusto",
];

/// O que o app observou fora da task (no Git e no ambiente) e o gate precisa
/// saber. Quem monta é `fluxo::avaliar_gate`; aqui só se lê, e o gate segue puro.
#[derive(Debug, Clone, Default)]
pub struct Fatos {
    /// Arquivos protegidos pela Constituição que a task alterou, com o padrão.
    pub protegidos_alterados: Vec<String>,
    /// Nomes dos segredos do ambiente cujo valor apareceu no código da task.
    pub segredos_no_codigo: Vec<String>,
    /// Projetos da task que o plano não cita (task com mais de um projeto).
    pub projetos_fora_do_plano: Vec<String>,
}

/// Avalia o gate da etapa em que a task está.
pub fn avaliar(task: &Task, spec: &Spec, config: &ConfigProjeto, fatos: &Fatos) -> Gate {
    let mut checagens = match task.etapa {
        Etapa::Especificar => gate_especificar(spec, task.pequena),
        Etapa::Planejar => gate_planejar(task, spec, fatos),
        Etapa::Implementar => gate_implementar(task, config),
        Etapa::Revisar => gate_revisar(task, config),
        Etapa::Qa => gate_qa(task, spec),
        Etapa::Concluida => Vec::new(),
    };
    // Em qualquer etapa: um agente perguntou e está esperando você.
    if !task.perguntas.is_empty() && task.etapa != Etapa::Concluida {
        let abertas = task.perguntas_abertas();
        checagens.push(bloqueia(
            "Perguntas dos agentes respondidas",
            abertas == 0,
            format!("{abertas} pergunta(s) esperando você. Responda no cartão de perguntas ou deixe o agente decidir."),
        ));
    }
    // Do Implementar ao QA, onde há código mudando, a Constituição é conferida.
    if (Etapa::Implementar..=Etapa::Qa).contains(&task.etapa) {
        checagens.extend(gate_constituicao(fatos));
    }
    // Uma checagem que você deixou como pendência (depende de fora) não trava:
    // vira aviso, com a pendência à vista.
    for c in checagens.iter_mut().filter(|c| !c.ok && c.nivel == Nivel::Bloqueia) {
        if let Some(p) = task.pendencias.iter().find(|p| p.aberta() && p.etapa == task.etapa && p.refere == referencia_checagem(&c.descricao)) {
            c.nivel = Nivel::Aviso;
            c.detalhe = format!("Pendência {}: {}", p.id, p.texto);
            c.pendencia = Some(p.id.clone());
        }
    }
    let passou = checagens.iter().all(|c| c.ok || c.nivel == Nivel::Aviso);
    Gate { etapa: task.etapa, passou, checagens }
}

// Atalhos para montar checagens sem repetir os campos.
/// Como uma pendência aponta para uma checagem do gate.
pub fn referencia_checagem(descricao: &str) -> String {
    format!("gate:{descricao}")
}

fn bloqueia(descricao: &str, ok: bool, detalhe: impl Into<String>) -> Checagem {
    Checagem { descricao: descricao.into(), ok, nivel: Nivel::Bloqueia, detalhe: if ok { String::new() } else { detalhe.into() }, pendencia: None }
}
fn aviso(descricao: &str, ok: bool, detalhe: impl Into<String>) -> Checagem {
    Checagem { descricao: descricao.into(), ok, nivel: Nivel::Aviso, detalhe: if ok { String::new() } else { detalhe.into() }, pendencia: None }
}

// ---------------------------------------------------------------------------
// Constituição: o que o app consegue conferir sozinho
// ---------------------------------------------------------------------------

fn gate_constituicao(f: &Fatos) -> Vec<Checagem> {
    vec![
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
    ]
}

// ---------------------------------------------------------------------------
// Especificar: a spec é clara e testável?
// ---------------------------------------------------------------------------

/// Mais critérios que isto, e a task já não é pequena.
const CRITERIOS_DE_UMA_PEQUENA: usize = 3;

fn gate_especificar(spec: &Spec, pequena: bool) -> Vec<Checagem> {
    let mut c = Vec::new();

    let objetivo = spec.texto_da_secao(spec::OBJETIVO);
    c.push(bloqueia("Objetivo escrito", !objetivo.is_empty(), "Preencha `## Objetivo`: o problema e o resultado esperado."));

    c.push(bloqueia(
        "Ao menos um critério de aceite",
        !spec.criterios.is_empty(),
        "Escreva critérios em `## Critérios de aceite`, no formato `- CA-01: Dado…, quando…, então…`.",
    ));

    let vazios: Vec<&str> = spec.criterios.iter().filter(|k| k.texto.len() < 10).map(|k| k.id.as_str()).collect();
    c.push(bloqueia("Todo critério tem texto", vazios.is_empty(), format!("Sem texto suficiente: {}.", vazios.join(", "))));

    let mut ids: Vec<&str> = spec.criterios.iter().map(|k| k.id.as_str()).collect();
    ids.sort_unstable();
    let repetidos: Vec<&str> = ids.windows(2).filter(|par| par[0] == par[1]).map(|par| par[0]).collect();
    c.push(bloqueia("Ids de critério únicos", repetidos.is_empty(), format!("Repetidos: {}.", repetidos.join(", "))));

    // Critério testável diz o resultado observável: "então…" (ou "deve…").
    let sem_resultado: Vec<&str> = spec
        .criterios
        .iter()
        .filter(|k| {
            let t = spec::normalizar(&k.texto);
            !(t.contains("entao") || t.contains("deve") || t.contains("retorna") || t.contains("exibe") || t.contains("mostra"))
        })
        .map(|k| k.id.as_str())
        .collect();
    c.push(aviso(
        "Critérios dizem o resultado esperado",
        sem_resultado.is_empty(),
        format!("Sem \"então…\" claro: {}. Diga o que se observa quando funciona.", sem_resultado.join(", ")),
    ));

    let vagos: Vec<String> = spec
        .criterios
        .iter()
        .filter_map(|k| {
            let t = spec::normalizar(&k.texto);
            TERMOS_VAGOS.iter().find(|v| contem_palavra(&t, v)).map(|v| format!("{} (\"{}\")", k.id, v))
        })
        .collect();
    c.push(aviso("Sem termos vagos nos critérios", vagos.is_empty(), format!("{}: troque por algo medível.", vagos.join(", "))));

    c.push(bloqueia(
        "Nenhuma pergunta em aberto",
        spec.perguntas_abertas.is_empty(),
        format!("{} pergunta(s) sem resposta em `## Perguntas em aberto`. Marque `[x]` quando responder.", spec.perguntas_abertas.len()),
    ));

    if pequena {
        c.push(aviso(
            "Cabe numa task pequena",
            spec.criterios.len() <= CRITERIOS_DE_UMA_PEQUENA,
            format!("{} critérios: talvez ela precise de um plano. Desmarque \"Task pequena\" para ter a etapa Planejar.", spec.criterios.len()),
        ));
    } else {
        let fora = spec.texto_da_secao(spec::FORA_DO_ESCOPO).trim_matches(|ch: char| ch == '-' || ch.is_whitespace()).to_string();
        c.push(aviso("Fora do escopo declarado", !fora.is_empty(), "Diga o que esta task NÃO faz: evita que a IA amplie o escopo."));
    }

    c
}

/// `true` se `palavra` aparece como palavra inteira em `texto` (ambos normalizados).
fn contem_palavra(texto: &str, palavra: &str) -> bool {
    texto.match_indices(palavra).any(|(i, _)| {
        let antes = texto[..i].chars().next_back();
        let depois = texto[i + palavra.len()..].chars().next();
        let borda = |c: Option<char>| c.map(|c| !c.is_alphanumeric()).unwrap_or(true);
        borda(antes) && borda(depois)
    })
}

// ---------------------------------------------------------------------------
// Planejar: o plano cobre cada critério e foi aprovado por você?
// ---------------------------------------------------------------------------

fn gate_planejar(task: &Task, spec: &Spec, fatos: &Fatos) -> Vec<Checagem> {
    let plano = spec.texto_da_secao(spec::PLANO);
    let mut c = vec![bloqueia("Plano escrito", !plano.is_empty(), "Preencha `## Plano` (ou peça ao Planejador).")];

    let sem_teste: Vec<&str> = spec.criterios.iter().filter(|k| !plano.contains(&k.id)).map(|k| k.id.as_str()).collect();
    c.push(bloqueia(
        "Todo critério tem como ser testado no plano",
        sem_teste.is_empty(),
        format!("O plano não cita: {}. Diga como cada um será verificado.", sem_teste.join(", ")),
    ));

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

// ---------------------------------------------------------------------------
// Implementar: o código existe e o comando de teste passa?
// ---------------------------------------------------------------------------

fn gate_implementar(task: &Task, config: &ConfigProjeto) -> Vec<Checagem> {
    let mut c = Vec::new();

    if config.comando_teste.trim().is_empty() {
        c.push(aviso("Comando de teste configurado", false, "Sem comando de teste, nada prova que o código compila. Configure em Projeto."));
    } else {
        let passou = task.verificacao.as_ref().map(|v| v.ok).unwrap_or(false);
        let detalhe = match &task.verificacao {
            None => "Clique em \"Rodar verificação\".".to_string(),
            Some(v) => format!("`{}` saiu com código {:?}.", v.comando, v.codigo_saida),
        };
        c.push(bloqueia("Verificação passou", passou, detalhe));

        // A verificação só vale se for mais nova que a última mudança de código.
        let em_dia = match (&task.verificacao, &task.codigo_alterado_em) {
            (Some(v), Some(alterado)) => v.em >= *alterado,
            (Some(_), None) => true,
            (None, _) => false,
        };
        c.push(bloqueia("Verificação depois da última mudança", em_dia, "O código mudou depois da verificação: rode de novo."));
    }

    c.push(aviso(
        "Implementação registrada",
        task.implementacao.is_some(),
        "O Desenvolvedor ainda não rodou. Se você implementou à mão, tudo bem: siga pela verificação.",
    ));
    c
}

// ---------------------------------------------------------------------------
// Revisar: o code review limpo e com nota mínima?
// ---------------------------------------------------------------------------

fn gate_revisar(task: &Task, config: &ConfigProjeto) -> Vec<Checagem> {
    let Some(ultima) = task.revisoes.last() else {
        return vec![bloqueia("Code review feito", false, "Peça a revisão ao Revisor.")];
    };
    let mut c = vec![bloqueia("Code review feito", true, "")];

    let bloqueantes: Vec<&str> = ultima
        .achados
        .iter()
        // Descartado, corrigido à mão ou adiado (pendência) não travam mais.
        .filter(|a| a.severidade == Severidade::Bloqueia && matches!(a.decisao, DecisaoAchado::Pendente | DecisaoAchado::Aceito))
        .map(|a| a.id.as_str())
        .collect();
    c.push(bloqueia(
        "Nenhum achado que bloqueia",
        bloqueantes.is_empty(),
        format!("Em aberto: {}. Corrija, marque como corrigido, descarte com motivo ou adie como pendência.", bloqueantes.join(", ")),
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

    let em_dia = match &task.codigo_alterado_em {
        Some(alterado) => ultima.em >= *alterado,
        None => true,
    };
    c.push(bloqueia("Revisão depois da última mudança", em_dia, "O código mudou depois da revisão: revise de novo."));
    c
}

// ---------------------------------------------------------------------------
// QA: todo critério testado e aprovado, no código atual?
// ---------------------------------------------------------------------------

fn gate_qa(task: &Task, spec: &Spec) -> Vec<Checagem> {
    let Some(ultima) = task.qa.last() else {
        return vec![bloqueia("QA rodou", false, "Peça ao QA para testar os critérios.")];
    };
    let mut c = vec![bloqueia("QA rodou", true, "")];

    let faltando: Vec<&str> = spec
        .criterios
        .iter()
        .filter(|k| !ultima.resultados.iter().any(|r| r.id == k.id))
        .map(|k| k.id.as_str())
        .collect();
    c.push(bloqueia("Todos os critérios testados", faltando.is_empty(), format!("Sem resultado: {}.", faltando.join(", "))));

    // Conferido à mão ou adiado (pendência) não travam mais.
    let (falharam, sem_teste): (Vec<&ResultadoCriterio>, Vec<&ResultadoCriterio>) = ultima
        .resultados
        .iter()
        .filter(|r| r.precisa_correcao())
        .partition(|r| r.status == StatusCriterio::Falhou);
    let ids = |lista: &[&ResultadoCriterio]| lista.iter().map(|r| r.id.as_str()).collect::<Vec<_>>().join(", ");
    // Uma frase inteira por caso (e não "CA-02 (falhou)"): assim a tela consegue
    // traduzir o detalhe pelo modelo da frase (veja `traduzir` em src/i18n.ts).
    let detalhe = match (falharam.is_empty(), sem_teste.is_empty()) {
        (true, true) => String::new(),
        (false, true) => format!("Falharam: {}.", ids(&falharam)),
        (true, false) => format!("Não testados: {}.", ids(&sem_teste)),
        (false, false) => format!("Falharam: {}. Não testados: {}.", ids(&falharam), ids(&sem_teste)),
    };
    c.push(bloqueia("Todos os critérios passaram", detalhe.is_empty(), detalhe));

    let sem_prova: Vec<&str> = ultima
        .resultados
        .iter()
        .filter(|r| match r.ajuste {
            AjusteCriterio::Nenhum => r.evidencia.trim().is_empty(),
            // A prova (ou o motivo) é sua.
            _ => r.nota_ajuste.trim().is_empty(),
        })
        .map(|r| r.id.as_str())
        .collect();
    c.push(bloqueia("Toda linha tem evidência", sem_prova.is_empty(), format!("Sem evidência: {}.", sem_prova.join(", "))));

    let em_dia = match &task.codigo_alterado_em {
        Some(alterado) => ultima.em >= *alterado,
        None => true,
    };
    c.push(bloqueia("QA depois da última mudança", em_dia, "O código mudou depois do QA: rode o QA de novo."));

    let abertas: Vec<&str> = task.pendencias.iter().filter(|p| p.aberta()).map(|p| p.id.as_str()).collect();
    c.push(aviso("Sem pendências em aberto", abertas.is_empty(), format!("{}: seguem na descrição do PR.", abertas.join(", "))));

    let revisao_em_dia = match (task.revisoes.last(), &task.codigo_alterado_em) {
        (Some(r), Some(alterado)) => r.em >= *alterado,
        _ => true,
    };
    c.push(aviso("Revisão ainda vale", revisao_em_dia, "Houve correção depois do code review. Considere revisar de novo."));
    c
}

#[cfg(test)]
mod testes {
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
            script: String::new(),
            observacao: String::new(),
            orientacao: String::new(),
            ajuste: AjusteCriterio::Nenhum,
            nota_ajuste: String::new(),
        };
        t.qa.push(RodadaQa { rodada: 1, em: "x".into(), resultados: vec![r] });
        assert!(!avaliar(&t, &spec_boa(), &ConfigProjeto::default(), &Fatos::default()).passou);
        t.qa[0].resultados[0].status = StatusCriterio::Passou;
        assert!(avaliar(&t, &spec_boa(), &ConfigProjeto::default(), &Fatos::default()).passou);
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
                script: String::new(),
                observacao: String::new(),
                orientacao: String::new(),
                ajuste: AjusteCriterio::ConferidoAMao,
                nota_ajuste: String::new(),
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
        assert!(g.passou, "{:?}", g.checagens);
        // A mesma pendência não vale em outra etapa.
        t.etapa = Etapa::Revisar;
        t.verificacao = None;
        assert!(avaliar(&t, &spec_boa(), &config, &Fatos::default()).checagens.iter().all(|c| c.pendencia.is_none()));
    }
}

