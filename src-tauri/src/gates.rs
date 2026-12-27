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

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::modelo::{AjusteCriterio, ConfigProjeto, DecisaoAchado, Etapa, Pendencia, ResultadoCriterio, Severidade, StatusCriterio, Task};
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
    /// Os testes do projeto travam: não rodaram, falharam ou são de antes da última
    /// mudança. A tela oferece rodar (e corrigir) em qualquer etapa, do Implementar ao QA.
    pub falta_verificar: bool,
    /// O código mudou depois da última verificação, tenha ela passado ou não.
    pub verificacao_velha: bool,
    /// O código mudou depois do último QA: os scripts dele precisam rodar de novo.
    pub qa_velho: bool,
}

/// Palavras que deixam um critério impossível de testar. Use números e fatos.
pub const TERMOS_VAGOS: &[&str] = &[
    "rapido", "facil", "intuitivo", "adequado", "amigavel", "otimizado", "melhor",
    "bonito", "simples", "etc", "e afins", "user-friendly", "eficiente", "robusto",
];

/// O que o gate pede de novo quando o código muda.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Conferencia {
    /// Os testes do projeto (`verificacao.rs`).
    Verificacao,
    Revisao,
    Qa,
}

/// Os arquivos que mudaram desde uma conferência (`conferido.rs` explica).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mudancas {
    /// Depois dela: ela não vale para o código de agora.
    pub depois: Vec<String>,
    /// Enquanto ela rodava: pode ter sido você, ou os próprios testes.
    pub durante: Vec<String>,
}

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
    /// O que as migrações da task apagam: `db/002.sql (DROP TABLE clientes)`.
    pub migracoes_destrutivas: Vec<String>,
    /// O que a task quebrou no contrato da API (contrato.rs).
    pub quebras_do_contrato: Vec<String>,
    /// Por que não deu para comparar o contrato da API.
    pub contrato_ilegivel: Option<String>,
    /// A task de que esta depende e que ainda não terminou, com a etapa dela.
    pub dependencia: Option<String>,
    /// O que mudou desde cada conferência, pelo conteúdo dos arquivos. A que não
    /// está aqui não tem com o que comparar: vale a data (`Task::codigo_alterado_em`).
    pub mudancas: BTreeMap<Conferencia, Mudancas>,
}

/// A checagem dos testes do projeto. É a mesma do Implementar ao QA.
const VERIFICACAO: &str = "Verificação passou";

/// Avalia o gate da etapa em que a task está.
pub fn avaliar(task: &Task, spec: &Spec, config: &ConfigProjeto, fatos: &Fatos) -> Gate {
    // Do Implementar ao QA há código mudando.
    let mexe_no_codigo = (Etapa::Implementar..=Etapa::Qa).contains(&task.etapa);
    // Uma correção em Revisar ou no QA também pode quebrar os testes do projeto.
    let mut checagens = if mexe_no_codigo { gate_verificacao(task, config, fatos) } else { Vec::new() };
    checagens.extend(match task.etapa {
        Etapa::Especificar => gate_especificar(spec, task.pequena),
        Etapa::Planejar => gate_planejar(task, spec, fatos),
        Etapa::Implementar => gate_implementar(task, config),
        Etapa::Revisar => gate_revisar(task, config, fatos),
        Etapa::Qa => gate_qa(task, spec, fatos),
        Etapa::Concluida => Vec::new(),
    });
    // A última etapa antes do código: a task de que esta depende já terminou?
    if task.depende_de.is_some() && !mexe_no_codigo && task.proxima_etapa() == Some(Etapa::Implementar) {
        checagens.push(bloqueia(
            "A task anterior terminou",
            fatos.dependencia.is_none(),
            format!("Esta depende de {}. Termine aquela antes de mexer no código.", fatos.dependencia.clone().unwrap_or_default()),
        ));
    }
    // Em qualquer etapa: um agente perguntou e está esperando você.
    if !task.perguntas.is_empty() && task.etapa != Etapa::Concluida {
        let abertas = task.perguntas_abertas();
        checagens.push(bloqueia(
            "Perguntas dos agentes respondidas",
            abertas == 0,
            format!("{abertas} pergunta(s) esperando você. Responda no cartão de perguntas ou deixe o agente decidir."),
        ));
    }
    if mexe_no_codigo {
        checagens.extend(gate_constituicao(fatos));
    }
    // Uma checagem que você deixou como pendência (depende de fora) não trava:
    // vira aviso, com a pendência à vista.
    for c in checagens.iter_mut().filter(|c| !c.ok && c.nivel == Nivel::Bloqueia) {
        // Vale na etapa em que você a deixou. A dos testes, até o QA: a checagem é a mesma.
        let vale_aqui = |p: &Pendencia| p.etapa == task.etapa || (mexe_no_codigo && c.descricao == VERIFICACAO);
        if let Some(p) = task.pendencias.iter().find(|p| p.aberta() && vale_aqui(p) && p.refere == referencia_checagem(&c.descricao)) {
            c.nivel = Nivel::Aviso;
            c.detalhe = format!("Pendência {}: {}", p.id, p.texto);
            c.pendencia = Some(p.id.clone());
        }
    }
    let passou = checagens.iter().all(|c| c.ok || c.nivel == Nivel::Aviso);
    // Depois das pendências: o que você adiou não é mais o próximo passo.
    let falta_verificar = checagens.iter().any(|c| c.descricao == VERIFICACAO && !c.ok && c.nivel == Nivel::Bloqueia);
    let velha = |qual: Conferencia, em: &str| mudou_depois(qual, em, task, fatos).is_some();
    let verificacao_velha = mexe_no_codigo && task.verificacao.as_ref().is_some_and(|v| velha(Conferencia::Verificacao, &v.em));
    let qa_velho = task.etapa == Etapa::Qa && task.qa.last().is_some_and(|q| velha(Conferencia::Qa, &q.em));
    Gate { etapa: task.etapa, passou, checagens, falta_verificar, verificacao_velha, qa_velho }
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
// Do Implementar ao QA: o que já foi conferido vale para o código de agora?
// ---------------------------------------------------------------------------

/// O que mudou no código depois de uma conferência feita em `em`. `None` = nada:
/// ela vale. Vem vazio quando só se sabe, pela data, que o Desenvolvedor mexeu.
fn mudou_depois(qual: Conferencia, em: &str, task: &Task, fatos: &Fatos) -> Option<String> {
    match fatos.mudancas.get(&qual) {
        Some(m) => (!m.depois.is_empty()).then(|| alguns(&m.depois)),
        None => task.codigo_alterado_em.as_ref().is_some_and(|alterado| em < alterado.as_str()).then(String::new),
    }
}

/// O que mudou enquanto a conferência rodava e pode ter sido você.
fn mudou_durante(qual: Conferencia, fatos: &Fatos) -> Option<String> {
    fatos.mudancas.get(&qual).filter(|m| !m.durante.is_empty()).map(|m| alguns(&m.durante))
}

/// Os primeiros nomes da lista, para caber numa linha.
fn alguns(nomes: &[String]) -> String {
    const CABEM: usize = 3;
    let mostrados = nomes[..nomes.len().min(CABEM)].join(", ");
    match nomes.len().saturating_sub(CABEM) {
        0 => mostrados,
        resto => format!("{} (+{})", mostrados, resto),
    }
}

/// Os testes do projeto passaram, e no código de agora?
fn gate_verificacao(task: &Task, config: &ConfigProjeto, fatos: &Fatos) -> Vec<Checagem> {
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
            let falharam: Vec<&str> = v.partes.iter().filter(|p| !p.ok).map(|p| p.nome.as_str()).collect();
            format!("Não passou: {}.", falharam.join(", "))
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

// ---------------------------------------------------------------------------
// Implementar: o código existe? (Se os testes passam, `gate_verificacao` diz.)
// ---------------------------------------------------------------------------

fn gate_implementar(task: &Task, config: &ConfigProjeto) -> Vec<Checagem> {
    let mut c = Vec::new();

    if config.provas().is_empty() {
        c.push(aviso("Comando de teste configurado", false, "Sem comando de teste, nada prova que o código compila. Configure em Projeto."));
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

fn gate_revisar(task: &Task, config: &ConfigProjeto, fatos: &Fatos) -> Vec<Checagem> {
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

// ---------------------------------------------------------------------------
// QA: todo critério testado e aprovado, no código atual?
// ---------------------------------------------------------------------------

fn gate_qa(task: &Task, spec: &Spec, fatos: &Fatos) -> Vec<Checagem> {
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

    let com_ressalva: Vec<&str> = ultima.resultados.iter().filter(|r| r.passou() && !r.ressalva.is_empty()).map(|r| r.id.as_str()).collect();
    if !com_ressalva.is_empty() {
        c.push(aviso("Critérios sem ressalva", false, format!("Com ressalva: {}. Vai junto na descrição do PR.", com_ressalva.join(", "))));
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

    let abertas: Vec<&str> = task.pendencias.iter().filter(|p| p.aberta()).map(|p| p.id.as_str()).collect();
    c.push(aviso("Sem pendências em aberto", abertas.is_empty(), format!("{}: seguem na descrição do PR.", abertas.join(", "))));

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
}

