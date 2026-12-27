//! Converte a resposta JSON de cada agente em dados do app.
//!
//! O Claude Code devolve o JSON já validado pelo schema (`--json-schema`), em
//! `structured_output`. Aqui ele vira uma struct Rust com `serde_json::from_value`
//! e depois é aplicado na `Task`. Se o JSON vier fora do formato, o erro diz qual
//! agente respondeu errado, em vez de corromper a task.
//!
//! Os structs `Saida*` espelham os arquivos de `schemas/`. Mudou um schema? Mude aqui.

use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::Value;

use crate::equipe;
use crate::erro::Resultado;
use crate::modelo::{
    agora, Achado, DecisaoAchado, Explicacao, ItemMemoria, Proposta, Raciocinio, RelatoImplementacao, ResultadoCriterio, Revisao,
    RodadaQa, ScriptDaTask, Severidade, StatusCriterio, Task,
};
use crate::prompts::Acao;
use crate::regra;
use crate::spec::Spec;

/// Uma pergunta de escopo, como o agente mandou (`perguntas` no schema de todos
/// os que trabalham nas etapas).
#[derive(Deserialize)]
struct PerguntaBruta {
    texto: String,
    #[serde(default)]
    motivo: String,
    #[serde(default)]
    opcoes: Vec<String>,
}

#[derive(Deserialize)]
struct SaidaEntrevistador {
    #[serde(default)]
    entendimento: String,
}

#[derive(Deserialize)]
struct SaidaEspecificador {
    spec: String,
    #[serde(default)]
    mudancas: Vec<String>,
}

#[derive(Deserialize)]
struct SaidaPlanejador {
    plano: String,
}

#[derive(Deserialize)]
struct SaidaDesenvolvedor {
    resumo: String,
    #[serde(default)]
    arquivos_alterados: Vec<String>,
    #[serde(default)]
    testes_rodados: String,
    #[serde(default)]
    pendencias: Vec<String>,
}

#[derive(Deserialize)]
struct AchadoBruto {
    severidade: Severidade,
    arquivo: String,
    #[serde(default)]
    linha: u32,
    problema: String,
    cenario: String,
    #[serde(default)]
    sugestao: String,
    #[serde(default)]
    regra: String,
    #[serde(default)]
    tipo: String,
    #[serde(default)]
    licao: String,
}

#[derive(Deserialize)]
struct SaidaRevisor {
    nota: f64,
    #[serde(default)]
    resumo: String,
    #[serde(default)]
    achados: Vec<AchadoBruto>,
}

#[derive(Deserialize)]
struct ResultadoBruto {
    id: String,
    status: StatusCriterio,
    como: String,
    evidencia: String,
    #[serde(default)]
    observacao: String,
    #[serde(default)]
    como_rodar: String,
    #[serde(default)]
    ressalva: String,
    /// Não vem do agente: `scripts_qa.rs` preenche com o script que gravou e rodou.
    #[serde(default)]
    arquivo_script: String,
}

#[derive(Deserialize)]
struct SaidaQa {
    resultados: Vec<ResultadoBruto>,
}

#[derive(Deserialize)]
struct SaidaArquivista {
    #[serde(default)]
    itens: Vec<ItemMemoria>,
}

/// O `arquivo`, o `simula` e o `problema` de cada um não vêm do agente:
/// `scripts_da_task.rs` preenche ao gravar.
#[derive(Deserialize)]
struct SaidaRoteirista {
    scripts: Vec<ScriptDaTask>,
}

/// Lê `valor` como `T`, com uma mensagem que diz quem respondeu errado.
///
/// `T: DeserializeOwned` é um "trait bound": a função aceita qualquer tipo que
/// saiba se montar a partir de JSON. O compilador gera uma versão por tipo.
fn ler<T: DeserializeOwned>(valor: &Value, quem: &str) -> Resultado<T> {
    serde_json::from_value(valor.clone()).map_err(|e| regra!("A resposta do {quem} veio fora do formato: {e}"))
}

/// Aplica a resposta do agente na task e guarda as perguntas que ele fez para
/// você e como ele chegou à solução. Devolve uma frase para o histórico.
pub fn aplicar(acao: Acao, valor: &Value, task: &mut Task, spec: &Spec) -> Resultado<String> {
    let nome = equipe::perfil(acao.papel()).nome;
    // As perguntas são lidas antes de mexer na task: fora do formato, nada muda.
    let brutas: Vec<PerguntaBruta> = match valor.get("perguntas") {
        Some(v) => ler(v, nome)?,
        None => Vec::new(),
    };
    let frase = aplicar_resposta(acao, valor, task, spec)?;
    guardar_raciocinio(acao, valor, task);
    let feitas = brutas.into_iter().filter(|p| !p.texto.trim().is_empty()).map(|p| task.nova_pergunta(acao.papel(), &p.texto, &p.motivo, p.opcoes)).filter(|entrou| *entrou).count();
    if acao == Acao::Perguntar {
        return Ok(if feitas == 0 { "Entrevistador não tem mais perguntas sobre o escopo.".into() } else { format!("{nome} fez {feitas} pergunta(s) sobre o escopo.") });
    }
    if feitas > 0 {
        task.registrar(format!("{nome} fez {feitas} pergunta(s) sobre o escopo."));
    }
    Ok(frase)
}

/// O raciocínio é um extra: sem ele, ou fora do formato (o Copilot não valida o
/// schema), a resposta continua valendo.
fn guardar_raciocinio(acao: Acao, valor: &Value, task: &mut Task) {
    let Some(explicacao) = valor.get("raciocinio").and_then(|v| serde_json::from_value::<Explicacao>(v.clone()).ok()) else { return };
    if explicacao.caminho.is_empty() && explicacao.solucao.trim().is_empty() {
        return;
    }
    task.raciocinios.push(Raciocinio { em: agora(), papel: acao.papel(), acao: acao.id().into(), etapa: task.etapa, explicacao });
}

/// Um resultado que passa para a rodada seguinte sem ser testado de novo.
pub fn copiar_da_rodada(r: &ResultadoCriterio, rodada: u32) -> ResultadoCriterio {
    let mut copia = r.clone();
    if !copia.observacao.starts_with("(da rodada") {
        copia.observacao = format!("(da rodada {rodada}) {}", copia.observacao).trim().to_string();
    }
    copia
}

fn aplicar_resposta(acao: Acao, valor: &Value, task: &mut Task, spec: &Spec) -> Resultado<String> {
    match acao {
        Acao::Perguntar => {
            let s: SaidaEntrevistador = ler(valor, "Entrevistador")?;
            task.entendimento = s.entendimento.trim().to_string();
            Ok(String::new()) // a frase depende de quantas perguntas entraram
        }
        Acao::Especificar => {
            let s: SaidaEspecificador = ler(valor, "Especificador")?;
            if s.spec.trim().is_empty() {
                return Err(regra!("O Especificador devolveu uma spec vazia."));
            }
            task.proposta = Some(Proposta::Spec { texto: s.spec, mudancas: s.mudancas });
            Ok("Especificador propôs uma nova versão da spec.".into())
        }
        Acao::Planejar => {
            let s: SaidaPlanejador = ler(valor, "Planejador")?;
            task.proposta = Some(Proposta::Plano { texto: s.plano });
            Ok("Planejador propôs um plano.".into())
        }
        Acao::Implementar | Acao::CorrigirVerificacao | Acao::CorrigirRevisao | Acao::CorrigirQa => {
            let s: SaidaDesenvolvedor = ler(valor, "Desenvolvedor")?;
            let correcao = acao != Acao::Implementar;
            task.implementacao = Some(RelatoImplementacao {
                resumo: s.resumo,
                arquivos_alterados: s.arquivos_alterados,
                testes_rodados: s.testes_rodados,
                pendencias: s.pendencias,
                correcao,
                em: agora(),
            });
            // O código mudou: verificação, revisão e QA anteriores ficam velhos.
            task.codigo_alterado_em = Some(agora());
            Ok(if correcao { "Desenvolvedor aplicou correções." } else { "Desenvolvedor implementou." }.into())
        }
        Acao::Revisar => {
            let s: SaidaRevisor = ler(valor, "Revisor")?;
            let rodada = task.revisoes.len() as u32 + 1;
            let achados = s
                .achados
                .into_iter()
                .enumerate()
                .map(|(i, a)| Achado {
                    id: format!("R{rodada}-{:02}", i + 1),
                    severidade: a.severidade,
                    arquivo: a.arquivo,
                    linha: (a.linha > 0).then_some(a.linha),
                    problema: a.problema,
                    cenario: a.cenario,
                    sugestao: a.sugestao,
                    regra: a.regra,
                    tipo: crate::erros_repetidos::normalizar_tipo(&a.tipo),
                    licao: a.licao,
                    decisao: DecisaoAchado::Pendente,
                    motivo_descarte: String::new(),
                    orientacao: String::new(),
                })
                .collect::<Vec<_>>();
            let n = achados.len();
            task.revisoes.push(Revisao { rodada, em: agora(), nota: s.nota.clamp(0.0, 10.0), resumo: s.resumo, achados });
            Ok(format!("Revisor fez a rodada {rodada}: nota {:.1}, {n} achado(s).", s.nota))
        }
        Acao::Qa | Acao::RetestarQa => {
            let s: SaidaQa = ler(valor, "QA")?;
            let rodada = task.qa.len() as u32 + 1;
            let mut resultados: Vec<ResultadoCriterio> = s
                .resultados
                .into_iter()
                .map(|r| {
                    // Guarda o texto do critério junto: a spec pode mudar depois.
                    let criterio = spec.criterios.iter().find(|k| k.id == r.id).map(|k| k.texto.clone()).unwrap_or_default();
                    // Só o que passou tem ressalva: a de um reprovado explica a falha.
                    let passou = r.status == StatusCriterio::Passou;
                    let (ressalva, sobra) = if passou { (r.ressalva, String::new()) } else { (String::new(), r.ressalva) };
                    ResultadoCriterio {
                        id: r.id,
                        criterio,
                        status: r.status,
                        como: r.como,
                        evidencia: r.evidencia,
                        observacao: format!("{} {}", r.observacao, sobra).trim().to_string(),
                        // Com script, é o comando dele que repete o teste.
                        como_rodar: if r.arquivo_script.is_empty() { r.como_rodar.trim().to_string() } else { String::new() },
                        script: r.arquivo_script,
                        ressalva: ressalva.trim().to_string(),
                        ..Default::default()
                    }
                })
                .collect();
            // Reteste: os critérios que não foram testados de novo vêm da rodada
            // anterior, como estavam (a prova continua valendo).
            if acao == Acao::RetestarQa {
                if let Some(anterior) = task.qa.last() {
                    // Os ids testados agora (a lista muda dentro do laço).
                    let testados: Vec<String> = resultados.iter().map(|n| n.id.clone()).collect();
                    for r in anterior.resultados.iter().filter(|r| !testados.contains(&r.id)) {
                        resultados.push(copiar_da_rodada(r, anterior.rodada));
                    }
                    // Na ordem da spec.
                    resultados.sort_by_key(|r| spec.criterios.iter().position(|k| k.id == r.id).unwrap_or(usize::MAX));
                }
            }
            let passaram = resultados.iter().filter(|r| r.status == StatusCriterio::Passou).count();
            let total = resultados.len();
            task.qa.push(RodadaQa { rodada, em: agora(), resultados });
            Ok(format!("QA fez a rodada {rodada}: {passaram} de {total} critério(s) passaram."))
        }
        Acao::Memoria => {
            let s: SaidaArquivista = ler(valor, "Arquivista")?;
            let n = s.itens.len();
            task.proposta = Some(Proposta::Memoria { itens: s.itens });
            Ok(format!("Arquivista propôs {n} item(ns) para a memória."))
        }
        Acao::Scripts => {
            let s: SaidaRoteirista = ler(valor, "Roteirista")?;
            let nomes: Vec<String> = s.scripts.iter().map(|x| x.nome.clone()).collect();
            for mut novo in s.scripts {
                novo.criado_em = agora();
                novo.ultima = None; // o que rodou antes era outro texto
                match task.scripts.iter_mut().find(|x| x.nome == novo.nome) {
                    Some(antigo) => *antigo = novo,
                    None => task.scripts.push(novo),
                }
            }
            Ok(format!("Roteirista escreveu: {}.", nomes.join(", ")))
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

    #[test]
    fn reteste_traz_os_criterios_que_ja_tinham_passado() {
        let mut t = Task::default();
        let spec = crate::spec::analisar("# T\n\n## Critérios de aceite\n- CA-01: Dado a, quando b, então c\n- CA-02: Dado d, quando e, então f\n");
        let v1 = json!({"resultados": [
            {"id": "CA-01", "status": "passou", "como": "teste x", "evidencia": "ok", "observacao": ""},
            {"id": "CA-02", "status": "falhou", "como": "teste y", "evidencia": "erro", "observacao": ""}
        ]});
        aplicar(Acao::Qa, &v1, &mut t, &spec).unwrap();
        let v2 = json!({"resultados": [{"id": "CA-02", "status": "passou", "como": "teste y", "evidencia": "ok agora", "observacao": ""}]});
        aplicar(Acao::RetestarQa, &v2, &mut t, &spec).unwrap();
        let r = &t.qa[1].resultados;
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].id, "CA-01");
        assert!(r[0].observacao.starts_with("(da rodada 1)"));
        assert_eq!(r[1].evidencia, "ok agora");
    }

    #[test]
    fn o_raciocinio_fica_na_etapa_em_que_a_task_estava() {
        let mut t = Task { etapa: crate::modelo::Etapa::Qa, ..Default::default() };
        let responder = |t: &mut Task, raciocinio: Value| {
            let v = json!({"resumo": "Corrigi.", "arquivos_alterados": ["frete.ts"], "testes_rodados": "", "pendencias": [], "perguntas": [], "raciocinio": raciocinio});
            aplicar(Acao::CorrigirQa, &v, t, &Spec::default()).unwrap();
        };
        responder(&mut t, json!({"pergunta": "Em que ordem?", "problema": "O cupom vem antes.", "caminho": ["Reproduzi", "Achei em calcular()"], "alternativas": [{"opcao": "Limitar na tela", "por_que_nao": "A API continua errada"}], "solucao": "Mudei a ordem.", "estudar": [{"conceito": "invariante", "onde": "frete.ts"}]}));
        let r = &t.raciocinios[0];
        assert_eq!((r.papel, r.acao.as_str(), r.etapa, r.explicacao.caminho.len()), (crate::modelo::Papel::Desenvolvedor, "corrigir_qa", crate::modelo::Etapa::Qa, 2));
        // Para a tela, os campos do agente vêm juntos com os do app, e voltam do disco iguais.
        let gravado = serde_json::to_value(r).unwrap();
        assert_eq!((&gravado["solucao"], &gravado["alternativas"][0]["por_que_nao"]), (&json!("Mudei a ordem."), &json!("A API continua errada")));
        assert_eq!(&serde_json::from_value::<Raciocinio>(gravado).unwrap(), r);

        // Vazio ou fora do formato não entra, e a correção vale do mesmo jeito.
        responder(&mut t, json!({"pergunta": "", "problema": "", "caminho": [], "alternativas": [], "solucao": " ", "estudar": []}));
        responder(&mut t, json!("pensei bastante"));
        assert_eq!((t.raciocinios.len(), t.implementacao.unwrap().resumo.as_str()), (1, "Corrigi."));
    }

    #[test]
    fn perguntas_de_qualquer_agente_ficam_na_task() {
        let mut t = Task::default();
        let v = json!({"entendimento": " Exportar o relatório. ", "perguntas": [
            {"texto": "Em que formato?", "motivo": "muda a biblioteca", "opcoes": ["CSV", "Excel"]},
            {"texto": "", "motivo": "", "opcoes": []}
        ]});
        assert_eq!(aplicar(Acao::Perguntar, &v, &mut t, &Spec::default()).unwrap(), "Entrevistador fez 1 pergunta(s) sobre o escopo.");
        assert_eq!(t.entendimento, "Exportar o relatório.");
        assert_eq!(t.perguntas[0].opcoes, vec!["CSV", "Excel"]);

        // O Especificador propõe a spec e pergunta na mesma resposta.
        let v = json!({"spec": "# T", "mudancas": [], "perguntas": [{"texto": "Quem exporta?", "motivo": "", "opcoes": []}]});
        aplicar(Acao::Especificar, &v, &mut t, &Spec::default()).unwrap();
        assert!(matches!(t.proposta, Some(Proposta::Spec { .. })));
        assert_eq!((t.perguntas[1].id.as_str(), t.perguntas[1].papel), ("Q2", crate::modelo::Papel::Especificador));
        assert!(t.historico.iter().any(|e| e.texto == "Especificador fez 1 pergunta(s) sobre o escopo."));

        // Sem dúvida nova, o Entrevistador diz isso.
        let v = json!({"entendimento": "", "perguntas": []});
        assert!(aplicar(Acao::Perguntar, &v, &mut t, &Spec::default()).unwrap().contains("não tem mais perguntas"));
        // Skill ou ferramenta antiga, sem o campo: continua valendo.
        aplicar(Acao::Planejar, &json!({"plano": "p"}), &mut t, &Spec::default()).unwrap();
        assert_eq!((t.perguntas.len(), t.raciocinios.len()), (2, 0));
    }

    #[test]
    fn revisao_numera_achados_e_converte_linha_zero() {
        let mut t = Task::default();
        let v = json!({
            "nota": 6.5, "resumo": "r",
            "achados": [
                {"severidade": "bloqueia", "arquivo": "a.rs", "linha": 0, "problema": "p", "cenario": "c", "sugestao": "s", "regra": ""},
                {"severidade": "sugestao", "arquivo": "b.rs", "linha": 12, "problema": "p", "cenario": "c", "sugestao": "s", "regra": "CA-01"}
            ]
        });
        aplicar(Acao::Revisar, &v, &mut t, &Spec::default()).unwrap();
        let r = &t.revisoes[0];
        assert_eq!(r.achados[0].id, "R1-01");
        assert_eq!(r.achados[0].linha, None);
        assert_eq!(r.achados[1].linha, Some(12));
    }

    #[test]
    fn implementacao_marca_codigo_alterado() {
        let mut t = Task::default();
        let v = json!({"resumo": "ok", "arquivos_alterados": ["a.rs"], "testes_rodados": "cargo test: ok", "pendencias": []});
        aplicar(Acao::Implementar, &v, &mut t, &Spec::default()).unwrap();
        assert!(t.codigo_alterado_em.is_some());
        assert!(!t.implementacao.unwrap().correcao);
    }

    #[test]
    fn resposta_fora_do_formato_vira_erro_legivel() {
        let mut t = Task::default();
        let erro = aplicar(Acao::Qa, &json!({"x": 1}), &mut t, &Spec::default()).unwrap_err();
        assert!(erro.to_string().contains("QA"));
    }
}
