//! A tabela do QA: as suas marcas, os ajustes, os rejects e as evidências.

use std::path::Path;

use super::{avaliar_gate, gravar, VisaoTask};
use crate::erro::Resultado;
use crate::gates::Conferencia;
use crate::modelo::{agora, AjusteCriterio, Etapa, Marca, Pendencia, Reject, ResultadoCriterio, RodadaQa, StatusCriterio, Task, TipoPendencia, CONFERIDO_A_MAO, REJEITADO};
use crate::spec::{self, Spec};
use crate::{armazem, conferido, git, multiprojeto, regra, saidas, scripts_qa};

/// O seu ajuste num critério que o QA não aprovou: conferido à mão (com a
/// evidência), adiado (vira pendência) ou desfazer.
pub fn ajustar_criterio(projeto: &Path, id: &str, criterio_id: &str, ajuste: AjusteCriterio, texto: &str, tipo: TipoPendencia) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    let texto = texto.trim();
    match ajuste {
        AjusteCriterio::ConferidoAMao if texto.is_empty() => return Err(regra!("Diga como você conferiu (vai na tabela de evidências).")),
        AjusteCriterio::Adiado if texto.is_empty() => return Err(regra!("Diga do que o critério depende.")),
        _ => {}
    }
    let r = task.ultimo_resultado(criterio_id).ok_or_else(|| regra!("{criterio_id} não está no último QA."))?;
    let antes = r.ajuste;
    // A sua marca se desfaz inteira. Um adiamento, só ele: a marca de baixo continua.
    if ajuste == AjusteCriterio::Nenhum && antes == AjusteCriterio::ConferidoAMao {
        if let Some(original) = r.antes_da_marca.take() {
            *r = *original;
        }
    }
    r.ajuste = ajuste;
    r.nota_ajuste = texto.to_string();
    let frase = match ajuste {
        AjusteCriterio::ConferidoAMao => format!("{criterio_id} conferido à mão: {texto}"),
        AjusteCriterio::Adiado => format!("{criterio_id} adiado como pendência {}: {texto}", task.nova_pendencia(tipo, texto, criterio_id)),
        AjusteCriterio::Nenhum => format!("Ajuste de {criterio_id} desfeito."),
    };
    // Desfez um adiamento: a pendência dele se encerra junto.
    if antes == AjusteCriterio::Adiado && ajuste != AjusteCriterio::Adiado {
        task.encerrar_pendencias(criterio_id, "ajuste desfeito");
    }
    task.registrar(frase);
    gravar(projeto, task)
}

/// O que acompanha uma marca sua na tabela do QA.
#[derive(Debug, Default)]
pub struct ProvaDaMarca {
    pub evidencia: String,
    pub ressalva: String,
    /// Os passos para alguém repetir o teste. `None`: ficam os que a linha já tinha.
    pub como_rodar: Option<String>,
}

/// A sua marca num critério, na tabela do QA: passou, passou com uma ressalva ou não
/// passou. Vale com o QA ou sem ele: a primeira marca abre uma rodada. "Nenhuma" devolve o
/// que a linha dizia antes.
pub fn marcar_criterio(projeto: &Path, id: &str, criterio_id: &str, marca: Marca, prova: &ProvaDaMarca) -> Resultado<VisaoTask> {
    // Marcar não mexe no código: o Git responde a mesma coisa do começo ao fim.
    git::sem_repetir(|| marcar(projeto, id, criterio_id, marca, prova))
}

fn marcar(projeto: &Path, id: &str, criterio_id: &str, marca: Marca, prova: &ProvaDaMarca) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    if task.etapa != Etapa::Qa {
        return Err(regra!("Os critérios são marcados na etapa QA; a task está em {}.", task.etapa.nome()));
    }
    let spec = spec::analisar(&armazem::ler_spec(projeto, id)?);
    let atual = match (task.ultimo_resultado(criterio_id), spec.criterios.iter().find(|c| c.id == criterio_id)) {
        (Some(linha), _) => linha.clone(),
        (None, Some(c)) => ResultadoCriterio { id: c.id.clone(), criterio: c.texto.clone(), ..Default::default() },
        (None, None) => return Err(regra!("O critério {criterio_id} não está na spec.")),
    };
    // Sem rodada, ou com o código diferente do que a última viu, a marca abre outra.
    let velha = !task.qa.is_empty() && avaliar_gate(projeto, &task, &spec)?.qa_velho;
    let abre = marca != Marca::Nenhuma && (task.qa.is_empty() || velha);
    let mut original = sem_a_marca(&atual);
    if abre && velha {
        // A prova era de outro código.
        original = scripts_qa::sem_prova(&original, task.qa.len() as u32);
    }
    let nova = linha_marcada(&atual, original, marca, prova)?;

    let membros = multiprojeto::membros(projeto, &task);
    let conferencia = abre.then(|| conferido::antes(&membros));
    if abre {
        let resultados = task.qa.last().map(scripts_qa::depois_da_mudanca).unwrap_or_default();
        task.abrir_rodada(agora(), resultados);
    }
    trocar_linha(&mut task, &spec, criterio_id, nova);
    if task.qa.last().is_some_and(|q| q.resultados.is_empty()) {
        task.qa.pop();
    }
    if atual.ajuste == AjusteCriterio::Adiado {
        task.encerrar_pendencias(criterio_id, "você marcou o critério");
    }
    task.registrar(match marca {
        Marca::Passou => format!("Você marcou {criterio_id}: passou."),
        Marca::Ressalva => format!("Você marcou {criterio_id}: passou com ressalva. {}", prova.ressalva.trim()),
        Marca::NaoPassou => format!("Você marcou {criterio_id}: não passou."),
        Marca::Nenhuma => format!("Marca de {criterio_id} desfeita."),
    });
    if let Some(c) = conferencia {
        c.guardar(&membros, &task, Conferencia::Qa);
    }
    gravar(projeto, task)
}

/// A linha como estava antes de você marcar: uma marca não se soma à outra.
fn sem_a_marca(linha: &ResultadoCriterio) -> ResultadoCriterio {
    match &linha.antes_da_marca {
        Some(original) => (**original).clone(),
        None => ResultadoCriterio { ajuste: AjusteCriterio::Nenhum, nota_ajuste: String::new(), ..linha.clone() },
    }
}

/// A linha com a marca. `None`: ela só existia pela marca, e sai junto.
///
/// A evidência (como você conferiu, ou o que aconteceu) só é dispensada quando a linha
/// já tem uma: o teste já tinha passado, e você só acrescenta a ressalva.
fn linha_marcada(atual: &ResultadoCriterio, original: ResultadoCriterio, marca: Marca, prova: &ProvaDaMarca) -> Resultado<Option<ResultadoCriterio>> {
    let ja_provou = original.status == StatusCriterio::Passou;
    let ressalva = prova.ressalva.trim();
    let evidencia = match prova.evidencia.trim() {
        "" if marca != Marca::NaoPassou && atual.ajuste == AjusteCriterio::ConferidoAMao => &atual.nota_ajuste,
        e => e,
    };
    let mut nova = ResultadoCriterio { orientacao: atual.orientacao.clone(), antes_da_marca: Some(Box::new(original.clone())), ..original };
    match marca {
        Marca::Nenhuma => {
            nova.antes_da_marca = None;
            let vazia = nova.status == StatusCriterio::NaoTestado && nova.como.is_empty() && nova.evidencia.is_empty() && nova.observacao.is_empty();
            return Ok((!vazia).then_some(nova));
        }
        Marca::Ressalva if ressalva.is_empty() => return Err(regra!("Diga qual é a ressalva.")),
        Marca::NaoPassou if evidencia.is_empty() => return Err(regra!("Diga o que aconteceu (vai na tabela de evidências).")),
        Marca::NaoPassou => {
            nova.status = StatusCriterio::Falhou;
            nova.como = CONFERIDO_A_MAO.into();
            nova.evidencia = evidencia.into();
            nova.ressalva.clear();
            nova.observacao.clear();
            // Passava com o defeito: não serve de prova, e o QA escreve outro.
            if ja_provou {
                nova.script.clear();
            }
        }
        Marca::Passou | Marca::Ressalva if !ja_provou && evidencia.is_empty() => return Err(regra!("Diga como você conferiu (vai na tabela de evidências).")),
        Marca::Passou | Marca::Ressalva => {
            nova.ressalva = if marca == Marca::Ressalva { ressalva.into() } else { String::new() };
            if !ja_provou {
                nova.ajuste = AjusteCriterio::ConferidoAMao;
                nova.nota_ajuste = evidencia.into();
            }
        }
    }
    // Com script, quem diz como rodar é o comando dele.
    if nova.script.is_empty() {
        nova.como_rodar = prova.como_rodar.as_deref().unwrap_or(&atual.como_rodar).trim().to_string();
    }
    Ok(Some(nova))
}

/// Troca (ou tira) a linha de um critério no último QA, na ordem da spec.
fn trocar_linha(task: &mut Task, spec: &Spec, criterio_id: &str, nova: Option<ResultadoCriterio>) {
    let Some(q) = task.qa.last_mut() else { return };
    q.resultados.retain(|r| r.id != criterio_id);
    q.resultados.extend(nova);
    q.resultados.sort_by_key(|r| spec.criterios.iter().position(|c| c.id == r.id).unwrap_or(usize::MAX));
}

/// O QA do time testou a entrega e devolveu. O critério que ele derrubou volta a
/// reprovar, com o relato como evidência, e a task volta para o QA: dali em diante é o
/// caminho de sempre (corrigir, testar de novo, provar).
///
/// `criterio_id` vazio: a spec não previa o caso. Então `esperado` vira um critério novo,
/// senão a correção não teria como ser provada.
pub fn registrar_reject(projeto: &Path, id: &str, texto: &str, criterio_id: &str, esperado: &str) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    if task.etapa < Etapa::Qa {
        return Err(regra!("Um reject é de uma task que já chegou ao QA; esta está em {}.", task.etapa.nome()));
    }
    let texto = texto.trim();
    if texto.is_empty() {
        return Err(regra!("Diga o que o QA encontrou."));
    }
    let novo = if criterio_id.is_empty() { criterio_do_reject(projeto, id, esperado)? } else { criterio_id.to_string() };
    let spec = spec::analisar(&armazem::ler_spec(projeto, id)?);
    let criterio = spec.criterios.iter().find(|c| c.id == novo).ok_or_else(|| regra!("O critério {novo} não está na spec."))?;

    // O primeiro reject abre uma rodada: a última, com o critério reprovado. Os seguintes
    // entram nela. A data continua sendo a do teste, porque o código testado é aquele.
    let rodada = match task.qa.last() {
        Some(q) if task.rodada_de_reject(q.rodada) => q.rodada,
        Some(q) => {
            let (em, resultados) = (q.em.clone(), q.resultados.iter().map(|r| saidas::copiar_da_rodada(r, q.rodada)).collect());
            task.abrir_rodada(em, resultados)
        }
        None => task.abrir_rodada(agora(), Vec::new()),
    };
    let reject = Reject { id: format!("RJ{}", task.rejects.len() + 1), em: agora(), texto: texto.to_string(), criterio: criterio.id.clone(), rodada };
    task.registrar(format!("O QA rejeitou {} ({}): {texto}", criterio.id, reject.id));
    let relatos: Vec<String> = task.rejects_abertos(&criterio.id).into_iter().chain([&reject]).map(|r| format!("{}: {}", r.id, r.texto)).collect();
    task.rejects.push(reject);

    // O script de antes passava com o defeito: não serve de prova, e o QA escreve outro.
    let linha = ResultadoCriterio {
        id: criterio.id.clone(),
        criterio: criterio.texto.clone(),
        status: StatusCriterio::Falhou,
        como: REJEITADO.into(),
        evidencia: relatos.join("\n"),
        ..Default::default()
    };
    trocar_linha(&mut task, &spec, &criterio.id, Some(linha));
    task.encerrar_pendencias(&criterio.id, "o QA rejeitou o critério");
    if task.etapa == Etapa::Concluida {
        task.etapa = Etapa::Qa;
        task.proposta = None; // a da memória é da etapa Concluída
    }
    gravar(projeto, task)
}

/// Põe na spec o critério que faltava, e devolve o id dele.
fn criterio_do_reject(projeto: &Path, id: &str, esperado: &str) -> Resultado<String> {
    // Uma linha só: é assim que a spec guarda um critério.
    let esperado = esperado.split_whitespace().collect::<Vec<_>>().join(" ");
    if esperado.is_empty() {
        return Err(regra!("Diga o que deveria acontecer: vira um critério de aceite novo."));
    }
    let spec_md = armazem::ler_spec(projeto, id)?;
    let novo = spec::analisar(&spec_md).proximo_criterio();
    armazem::gravar_spec(projeto, id, &spec::acrescentar_na_secao(&spec_md, "Critérios de aceite", &[format!("- {novo}: {esperado}")]))?;
    Ok(novo)
}

/// A tabela de evidências do último QA, em Markdown (para colar no PR).
pub fn tabela_evidencias(projeto: &Path, id: &str) -> Resultado<String> {
    let task = armazem::ler_task(projeto, id)?;
    let rodada = task.qa.last().ok_or_else(|| regra!("O QA ainda não rodou."))?;
    Ok(tabela_markdown(&task, rodada))
}

pub(super) fn tabela_markdown(task: &Task, rodada: &RodadaQa) -> String {
    // Célula de tabela Markdown não pode ter `|` nem quebra de linha.
    let celula = |s: &str| s.replace('|', "\\|").replace('\n', " ");
    let mut t = format!("### Evidências dos testes · {} (QA rodada {}, {})\n\n", task.titulo, rodada.rodada, rodada.em.get(..16).unwrap_or(&rodada.em).replace('T', " "));
    t.push_str("| Critério | Status | Como foi testado | Evidência |\n|---|---|---|---|\n");
    for r in &rodada.resultados {
        let status = match (r.ajuste, r.status) {
            // O seu ajuste aparece como tal: honesto com quem lê o PR.
            (AjusteCriterio::ConferidoAMao, _) if !r.ressalva.is_empty() => "⚠️ Conferido à mão, com ressalva",
            (AjusteCriterio::ConferidoAMao, _) => "✅ Conferido à mão",
            (AjusteCriterio::Adiado, _) => "⏸ Pendente (depende de fora)",
            (_, StatusCriterio::Passou) if !r.ressalva.is_empty() => "⚠️ Passou com ressalva",
            (_, StatusCriterio::Passou) => "✅ Passou",
            (_, StatusCriterio::Falhou) => "❌ Não passou",
            (_, StatusCriterio::NaoTestado) => "⚪ Não testado",
        };
        let mut evidencia = match r.ajuste {
            AjusteCriterio::Nenhum => r.evidencia.clone(),
            _ if r.evidencia.is_empty() => r.nota_ajuste.clone(),
            _ => format!("{} (QA: {})", r.nota_ajuste, r.evidencia),
        };
        if !r.ressalva.is_empty() {
            evidencia.push_str(&format!(" **Ressalva:** {}", r.ressalva));
        }
        let mut como = if r.como.is_empty() { String::new() } else { format!("`{}`", celula(&r.como)) };
        if !r.script.is_empty() && r.status != StatusCriterio::NaoTestado {
            como.push_str(&format!(" (script `{}`, 2 execuções iguais)", r.script));
        }
        if !r.como_rodar.is_empty() {
            como.push_str(&format!(" **Para repetir:** {}", celula(&r.como_rodar)));
        }
        t.push_str(&format!("| **{}** {} | {status} | {} | {} |\n", r.id, celula(&r.criterio), como.trim(), celula(&evidencia)));
    }
    let abertas: Vec<&Pendencia> = task.pendencias.iter().filter(|p| p.aberta()).collect();
    if !abertas.is_empty() {
        t.push_str("\n**Pendências** (não travaram a entrega; dependem de fora):\n\n");
        for p in abertas {
            let tipo = if p.tipo == TipoPendencia::Negocio { "decisão de negócio" } else { "dependência externa" };
            t.push_str(&format!("- {} ({tipo}): {}\n", p.id, celula(&p.texto)));
        }
    }
    if !task.rejects.is_empty() {
        t.push_str("\n**Rejects do QA** (cada um é um caso de teste do critério dele, na tabela acima):\n\n");
        for r in &task.rejects {
            t.push_str(&format!("- {} ({}): {}\n", r.id, r.criterio, celula(&r.texto)));
        }
    }
    t
}

#[cfg(test)]
mod testes {
    use crate::fluxo::apoio::*;

    #[test]
    fn tabela_escapa_barra_vertical() {
        let task = Task { titulo: "T".into(), ..Default::default() };
        let rodada = RodadaQa {
            rodada: 1,
            em: "2026-12-20T10:00:00-03:00".into(),
            resultados: vec![ResultadoCriterio {
                id: "CA-01".into(),
                criterio: "a | b".into(),
                status: StatusCriterio::Passou,
                como: "cargo test".into(),
                evidencia: "ok".into(),
                ..Default::default()
            }],
        };
        let t = tabela_markdown(&task, &rodada);
        assert!(t.contains("a \\| b"));
        assert!(t.contains("✅ Passou"));
    }

    #[test]
    fn adiar_e_resolver_um_criterio_devolve_ele_para_a_correcao() {
        let p = ProjetoTeste::novo("pendencia");
        let id = criar_task(&p.0, "X").unwrap().task.id;
        let mut t = p.task(&id);
        t.etapa = Etapa::Qa;
        t.qa.push(RodadaQa {
            rodada: 1,
            em: agora(),
            resultados: vec![ResultadoCriterio {
                id: "CA-01".into(),
                criterio: "c".into(),
                status: StatusCriterio::Falhou,
                como: "x".into(),
                evidencia: "y".into(),
                ..Default::default()
            }],
        });
        armazem::gravar_task(&p.0, &t).unwrap();

        assert!(ajustar_criterio(&p.0, &id, "CA-01", AjusteCriterio::Adiado, "  ", TipoPendencia::Externa).is_err(), "adiar pede o motivo");
        let v = ajustar_criterio(&p.0, &id, "CA-01", AjusteCriterio::Adiado, "depende do time de pagamentos", TipoPendencia::Externa).unwrap();
        assert_eq!(v.task.pendencias.len(), 1);
        assert_eq!(v.task.pendencias[0].refere, "CA-01");
        assert!(!v.task.qa[0].resultados[0].precisa_correcao());

        let v = resolver_pendencia(&p.0, &id, "P1", "o time liberou").unwrap();
        assert!(!v.task.pendencias[0].aberta());
        assert!(v.task.qa[0].resultados[0].precisa_correcao(), "voltou a valer");
    }

    /// A tabela do QA é sua também: você marca sem o agente, por cima dele, e desfaz.
    #[test]
    fn voce_marca_cada_criterio_passou_com_ressalva_ou_nao() {
        let p = ProjetoTeste::novo("marcas");
        let id = criar_task(&p.0, "Frete").unwrap().task.id;
        salvar_spec(&p.0, &id, "# Frete\n\n## Critérios de aceite\n- CA-01: Dado R$ 100, então o frete é 0\n- CA-02: Dado R$ 99, então o frete é 15\n").unwrap();
        let marcar = |criterio: &str, marca, evidencia: &str, ressalva: &str| marcar_criterio(&p.0, &id, criterio, marca, &prova(evidencia, ressalva));
        assert!(marcar("CA-01", Marca::Passou, "vi", "").unwrap_err().to_string().contains("Especificar"));
        p.mudar(&id, |t| t.etapa = Etapa::Qa);

        // Sem rodada nenhuma, a primeira marca abre uma. Toda marca tem a sua prova.
        for (criterio, marca, evidencia, ressalva) in [("CA-01", Marca::Passou, " ", ""), ("CA-01", Marca::NaoPassou, "", ""), ("CA-01", Marca::Ressalva, "vi", " "), ("CA-09", Marca::Passou, "vi", "")] {
            assert!(marcar(criterio, marca, evidencia, ressalva).is_err(), "{criterio} {marca:?}");
        }
        let v = marcar("CA-02", Marca::Passou, "Fechei um pedido de R$ 99.", "").unwrap();
        assert_eq!((v.task.qa.len(), v.task.qa[0].resultados.len(), v.gate.passou), (1, 1, false));
        // Os passos vão junto, e só saem se você os apagar.
        for (passos, esperado) in [(Some(" 1. Abra /frete "), "1. Abra /frete"), (None, "1. Abra /frete"), (Some(""), "")] {
            let v = marcar_criterio(&p.0, &id, "CA-02", Marca::Passou, &ProvaDaMarca { como_rodar: passos.map(Into::into), ..prova("Fechei um pedido de R$ 99.", "") }).unwrap();
            assert_eq!(v.task.qa[0].resultados[0].como_rodar, esperado);
        }
        // O critério que ainda não entrou na rodada também é para o QA testar.
        let s = spec::analisar(&v.spec_md);
        assert!(conferir_pre_condicoes(Acao::RetestarQa, &v.task, &s).is_ok() && conferir_pre_condicoes(Acao::CorrigirQa, &v.task, &s).is_err());
        let v = marcar("CA-01", Marca::Ressalva, "Vi na tela.", "Só com o cache limpo.").unwrap();
        let r = &v.task.qa[0].resultados;
        assert_eq!((v.task.qa.len(), r[0].id.as_str(), r[0].ajuste, r[0].ressalva.as_str()), (1, "CA-01", AjusteCriterio::ConferidoAMao, "Só com o cache limpo."));
        assert!(v.gate.passou && v.gate.checagens.iter().any(|c| c.detalhe.contains("Com ressalva: CA-01")), "{:?}", v.gate.checagens);
        let tabela = tabela_evidencias(&p.0, &id).unwrap();
        assert!(tabela.contains("| ⚠️ Conferido à mão, com ressalva |  | Vi na tela. **Ressalva:** Só com o cache limpo. |"), "{tabela}");

        // Uma marca troca a outra, e desfazer devolve a linha (aqui, nenhuma).
        let v = marcar("CA-01", Marca::NaoPassou, "O frete veio 15.", "").unwrap();
        let r = &v.task.qa[0].resultados[0];
        assert_eq!((r.status, r.ajuste, r.como.as_str(), r.evidencia.as_str(), r.ressalva.as_str()), (StatusCriterio::Falhou, AjusteCriterio::Nenhum, CONFERIDO_A_MAO, "O frete veio 15.", ""));
        assert!(!v.gate.passou && conferir_pre_condicoes(Acao::CorrigirQa, &v.task, &s).is_ok());
        assert_eq!(marcar("CA-01", Marca::Nenhuma, "", "").unwrap().task.qa[0].resultados.len(), 1);
        assert!(marcar("CA-02", Marca::Nenhuma, "", "").unwrap().task.qa.is_empty());

        // Por cima do agente: o que já passou aceita uma ressalva sem outra prova…
        let mut t = p.task(&id);
        let resposta = serde_json::json!({"resultados": [
            {"id": "CA-01", "status": "passou", "como": "fecha um pedido", "evidencia": "frete 0", "arquivo_script": "ca-01.sh", "como_rodar": "sobra"},
            {"id": "CA-02", "status": "passou", "como": "tela", "evidencia": "15", "como_rodar": "1. Abra /frete\n2. Digite 99", "ressalva": "Sem cupom."},
        ]});
        saidas::aplicar(Acao::Qa, &resposta, &mut t, &s).unwrap();
        armazem::gravar_task(&p.0, &t).unwrap();
        let v = abrir_task(&p.0, &id).unwrap();
        assert_eq!(v.comandos_qa["CA-01"], format!("bash .memoria/tasks/{id}/testes/ca-01.sh"));
        assert_eq!((v.comandos_qa.len(), v.task.qa[0].resultados[0].como_rodar.as_str(), v.task.qa[0].resultados[1].ressalva.as_str()), (1, "", "Sem cupom."));
        assert!(tabela_evidencias(&p.0, &id).unwrap().contains("| ⚠️ Passou com ressalva | `tela` **Para repetir:** 1. Abra /frete 2. Digite 99 | 15 **Ressalva:** Sem cupom. |"), "{}", tabela_evidencias(&p.0, &id).unwrap());
        let v = marcar("CA-01", Marca::Ressalva, "", "Só em reais.").unwrap();
        let r = &v.task.qa[0].resultados[0];
        assert_eq!((r.ajuste, r.evidencia.as_str(), r.script.as_str(), r.ressalva.as_str()), (AjusteCriterio::Nenhum, "frete 0", "ca-01.sh", "Só em reais."));
        // …e se você viu falhar, o script que passava não serve mais de prova.
        let r = marcar("CA-01", Marca::NaoPassou, "Deu 15.", "").unwrap().task.qa[0].resultados[0].clone();
        assert_eq!((r.status, r.script.as_str()), (StatusCriterio::Falhou, ""));
        // Adiar e voltar atrás não apaga a sua marca. Marcar de novo encerra a pendência.
        ajustar_criterio(&p.0, &id, "CA-01", AjusteCriterio::Adiado, "o outro time", TipoPendencia::Externa).unwrap();
        let v = ajustar_criterio(&p.0, &id, "CA-01", AjusteCriterio::Nenhum, "", TipoPendencia::Externa).unwrap();
        assert_eq!(v.task.qa[0].resultados[0].evidencia, "Deu 15.");
        ajustar_criterio(&p.0, &id, "CA-01", AjusteCriterio::Adiado, "o outro time", TipoPendencia::Externa).unwrap();
        let v = marcar("CA-01", Marca::Nenhuma, "", "").unwrap();
        assert!(v.gate.passou && v.task.pendencias.iter().all(|p| !p.aberta()));
        assert_eq!((v.task.qa[0].resultados[0].evidencia.as_str(), v.task.qa[0].resultados[0].script.as_str()), ("frete 0", "ca-01.sh"));
    }

    /// O código mudou depois do QA: marcar um critério não faz os outros valerem.
    #[test]
    fn marcar_depois_de_o_codigo_mudar_abre_outra_rodada() {
        let p = ProjetoTeste::novo("marcas-velhas");
        let id = criar_task(&p.0, "Frete").unwrap().task.id;
        salvar_spec(&p.0, &id, "# Frete\n\n## Critérios de aceite\n- CA-01: um\n- CA-02: dois\n- CA-03: três\n").unwrap();
        let mut t = p.task(&id);
        t.etapa = Etapa::Qa;
        let linha = |id: &str, status, script: &str| ResultadoCriterio { id: id.into(), status, como: "c".into(), evidencia: "e".into(), script: script.into(), ressalva: "r".into(), ..Default::default() };
        t.qa.push(RodadaQa { rodada: 1, em: "2026-01-01T10:00:00-03:00".into(), resultados: vec![linha("CA-01", StatusCriterio::Passou, "ca-01.sh"), linha("CA-02", StatusCriterio::Passou, ""), linha("CA-03", StatusCriterio::Falhou, "")] });
        armazem::gravar_task(&p.0, &t).unwrap();
        marcar_criterio(&p.0, &id, "CA-01", Marca::Ressalva, &prova("", "minha")).unwrap();
        let mut t = p.task(&id);
        t.codigo_alterado_em = Some("2026-01-01T11:00:00-03:00".into());
        armazem::gravar_task(&p.0, &t).unwrap();

        // A prova de antes era de outro código: só com a ressalva, não dá.
        assert!(marcar_criterio(&p.0, &id, "CA-02", Marca::Ressalva, &prova("", "x")).is_err());
        let v = marcar_criterio(&p.0, &id, "CA-02", Marca::Passou, &prova("Testei de novo.", "")).unwrap();
        assert_eq!((v.task.qa.len(), v.gate.qa_velho, v.gate.passou), (2, false, false));
        let r = &v.task.qa[1].resultados;
        assert_eq!((r[0].status, r[0].ressalva.as_str(), r[1].ajuste, r[2].status), (StatusCriterio::NaoTestado, "", AjusteCriterio::ConferidoAMao, StatusCriterio::Falhou));
        assert!(r[0].observacao.contains("rode o script de novo"), "{}", r[0].observacao);
        assert_eq!(v.task.qa[0].resultados[0].ressalva, "minha", "a rodada de antes fica como estava");
        // Desfazer não traz a prova velha de volta.
        for criterio in ["CA-01", "CA-02"] {
            let v = marcar_criterio(&p.0, &id, criterio, Marca::Nenhuma, &prova("", "")).unwrap();
            assert!(v.task.qa[1].resultados.iter().filter(|r| r.id == criterio).all(|r| r.status == StatusCriterio::NaoTestado), "{criterio}");
        }
    }

    /// Reiniciada, a task ainda aceita um reject, e o de antes segue como caso de teste.
    #[test]
    fn reject_depois_de_reiniciar_o_qa() {
        let p = ProjetoTeste::novo("reject-reinicio");
        let id = task_concluida(&p, "Frete").id;
        salvar_spec(&p.0, &id, "# Frete\n\n## Critérios de aceite\n- CA-01: um\n").unwrap();
        registrar_reject(&p.0, &id, "Quebrou.", "CA-01", "").unwrap();
        let v = reiniciar(&p.0, &id, Etapa::Qa, false, false).unwrap();
        assert!(v.task.qa.is_empty() && v.task.rejects_abertos("CA-01").len() == 1);
        let v = registrar_reject(&p.0, &id, "De novo.", "CA-01", "").unwrap();
        assert_eq!((v.task.qa.len(), v.task.qa[0].resultados[0].evidencia.as_str()), (1, "RJ1: Quebrou.\nRJ2: De novo."));
    }

    /// O QA do time devolve uma task concluída: o critério cai, a correção recebe o relato e
    /// o QA do app tem que reproduzir o caso para aprovar de novo.
    #[test]
    fn reject_derruba_o_criterio_e_traz_a_task_de_volta_ao_qa() {
        let p = ProjetoTeste::novo("reject");
        let mut t = task_concluida(&p, "Frete");
        let id = t.id.clone();
        salvar_spec(&p.0, &id, "# Frete\n\n## Critérios de aceite\n- CA-01: Dado R$ 100, então o frete é 0\n- CA-02: Dado R$ 99, então o frete é 15\n\n## Plano\nFeito.\n").unwrap();
        let testado = |lista: &[&str]| {
            let itens: Vec<_> = lista.iter().map(|id| serde_json::json!({"id": id, "status": "passou", "como": "script", "evidencia": "ok", "arquivo_script": "x.sh"})).collect();
            serde_json::json!({ "resultados": itens })
        };
        let spec_atual = || spec::analisar(&armazem::ler_spec(&p.0, &id).unwrap());
        saidas::aplicar(Acao::Qa, &testado(&["CA-01", "CA-02"]), &mut t, &spec_atual()).unwrap();
        t.qa[0].em = "2026-01-01T10:00:00-03:00".into();
        armazem::gravar_task(&p.0, &t).unwrap();
        let mensagem = |task: &Task, acao| {
            let (s, config) = (spec_atual(), ConfigProjeto::default());
            prompts::mensagem(acao, &Contexto { task, spec_md: "", spec: &s, config: &config, decisoes: "", diff: None, instrucao: "", variaveis: &[], dados: &[], anexos: &[], projetos: "", regras_de_negocio: "", qa_rodando: "", scripts: "", tipos_de_erro: &[] })
        };

        for (texto, criterio) in [("  ", "CA-02"), ("x", "CA-09"), ("x", "")] {
            assert!(registrar_reject(&p.0, &id, texto, criterio, " ").is_err(), "{texto} {criterio}");
        }
        let v = registrar_reject(&p.0, &id, "Com cupom, o frete fica negativo.", "CA-02", "").unwrap();
        assert_eq!((v.task.etapa, v.task.qa.len(), v.gate.passou), (Etapa::Qa, 2, false));
        let r = &v.task.qa[1].resultados;
        assert_eq!((r[0].status, r[0].observacao.as_str()), (StatusCriterio::Passou, "(da rodada 1)"));
        assert_eq!((r[1].status, r[1].como.as_str(), r[1].evidencia.as_str(), r[1].script.as_str()), (StatusCriterio::Falhou, REJEITADO, "RJ1: Com cupom, o frete fica negativo.", ""));
        assert_eq!(v.task.qa[1].em, v.task.qa[0].em, "o código testado é o mesmo: a data não muda");
        assert!(v.task.qa[0].resultados.iter().all(|r| r.status == StatusCriterio::Passou), "o que já foi provado fica como estava");

        // Outro reject, que a spec não previa: critério novo, na mesma rodada.
        let v = registrar_reject(&p.0, &id, "Sem CEP, a tela trava.", "", "[http] Dado um pedido sem CEP,\n então pede o CEP").unwrap();
        assert!(v.spec_md.contains("- CA-02: Dado R$ 99, então o frete é 15\n- CA-03: [http] Dado um pedido sem CEP, então pede o CEP\n\n## Plano"), "{}", v.spec_md);
        let novo = &v.task.qa[1].resultados[2];
        assert_eq!((v.task.qa.len(), novo.id.as_str(), novo.criterio.as_str()), (2, "CA-03", "Dado um pedido sem CEP, então pede o CEP"));

        // O Desenvolvedor recebe cada relato uma vez, com a ordem de achar a causa primeiro.
        let m = mensagem(&v.task, Acao::CorrigirQa);
        assert!(m.matches("o frete fica negativo").count() == 1 && m.contains("Sem CEP") && m.contains("ache a causa antes") && !m.contains("- CA-01"), "{m}");
        // O QA testa só os rejeitados e tem que reproduzir os casos.
        let m = mensagem(&v.task, Acao::RetestarQa);
        assert!(m.contains("- RJ1 (CA-02): Com cupom") && m.contains("- RJ2 (CA-03): Sem CEP") && !m.contains("- CA-01"), "{m}");
        let historico = crate::painel::resumo(&p.0).unwrap().historico;
        assert_eq!(historico.iter().filter(|l| l.tipo == "qa").count(), 1, "registrar um reject não é uma rodada de testes");

        // Testado de novo: os rejects estão resolvidos, e seguem como caso de teste.
        let mut t = v.task;
        saidas::aplicar(Acao::RetestarQa, &testado(&["CA-02", "CA-03"]), &mut t, &spec_atual()).unwrap();
        assert!(t.rejects_abertos("CA-02").is_empty() && conferir_pre_condicoes(Acao::CorrigirQa, &t, &spec_atual()).is_err());
        assert!(mensagem(&t, Acao::Qa).contains("- RJ1 (CA-02): Com cupom"));
        armazem::gravar_task(&p.0, &t).unwrap();
        assert!(tabela_evidencias(&p.0, &id).unwrap().contains("- RJ2 (CA-03): Sem CEP, a tela trava."));
        // Rejeitado outra vez: rodada nova, só com o relato novo.
        let v = registrar_reject(&p.0, &id, "O cupom some.", "CA-02", "").unwrap();
        assert_eq!((v.task.qa.len(), v.task.qa[3].resultados[1].evidencia.as_str()), (4, "RJ3: O cupom some."));

        // Antes do QA não há o que rejeitar.
        voltar_para(&p.0, &id, Etapa::Revisar).unwrap();
        assert!(registrar_reject(&p.0, &id, "x", "CA-02", "").unwrap_err().to_string().contains("Revisar"));
    }
}
