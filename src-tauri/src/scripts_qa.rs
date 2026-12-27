//! Os scripts de teste do QA: um arquivo por critério de aceite, que o próprio
//! app roda (o que é comum a todo script está em `scripts.rs`). É o que torna o resultado determinístico:
//!
//! - o QA **escreve** o script (vem no JSON da resposta; ele continua sem editar
//!   arquivos) e o app o grava em `.memoria/tasks/<id>/testes/ca-01.mjs`;
//! - o app **roda** cada um duas vezes, no mesmo ambiente, e quem decide é o
//!   código de saída: 0 passou, 1 falhou, outro = não deu para testar. Resultados
//!   diferentes nas duas vezes = script instável, que não prova nada;
//! - rodar **de novo** não gasta token: depois de uma correção, o mesmo script que
//!   falhou tem que passar (`repetir_rodada`).

use std::time::Duration;

use serde_json::{json, Value};

use crate::ambiente;
use crate::modelo::{AjusteCriterio, ResultadoCriterio, RodadaQa, StatusCriterio};
use crate::saidas;
use crate::scripts::{self, Playwright, Rodador, Tipo};
use crate::spec::Spec;
use crate::verificacao;

/// A pasta dos scripts do QA, dentro da pasta da task.
pub const PASTA: &str = "testes";

/// Quanto um script pode demorar (o primeiro pode compilar o projeto).
const LIMITE: Duration = Duration::from_secs(300);

/// Quanto da saída do script vai para a tabela (o final, onde está a conclusão).
const MAX_EVIDENCIA: usize = 600;

/// O que o app concluiu ao rodar um script.
struct Veredito {
    status: StatusCriterio,
    evidencia: String,
    /// O que o dev precisa saber além do status (vazio = nada).
    aviso: String,
}

impl Rodador<'_> {
    /// Roda o script duas vezes e decide pelo código de saída. Nunca falha: um
    /// problema para rodar vira "não testado", com o motivo.
    fn julgar(&self, arquivo: &str) -> Veredito {
        let nao_testado = |evidencia: String, aviso: String| Veredito { status: StatusCriterio::NaoTestado, evidencia, aviso };
        let Some(tipo) = Tipo::do_arquivo(arquivo) else {
            return nao_testado(String::new(), format!("O app não sabe rodar {arquivo}."));
        };
        let Some(programa) = tipo.programa() else {
            return nao_testado(String::new(), format!("Este PC não tem como rodar {arquivo}: falta {}.", tipo.programas.join(" ou ")));
        };
        match self.pasta(PASTA) {
            Ok(p) if p.join(arquivo).is_file() => {}
            _ => return nao_testado(String::new(), format!("O script {arquivo} não está mais na pasta da task: peça ao QA para testar de novo.")),
        }
        let mut codigos = Vec::new();
        let mut evidencia = String::new();
        for _ in 0..2 {
            // Parar mata o script, e no Windows ele sai com código 1: sem conferir,
            // pareceria um critério reprovado.
            let v = if (self.deve_parar)() { None } else { Some(self.uma_vez(PASTA, arquivo, tipo, &programa, &[], Some(LIMITE))) };
            if (self.deve_parar)() {
                return nao_testado(evidencia, "Você parou antes de o script terminar.".into());
            }
            match v {
                Some(Ok(v)) => {
                    let saida = if tipo.eh_playwright() { Playwright::resumir(&v.saida) } else { v.saida.clone() };
                    evidencia = verificacao::final_do_texto(&ambiente::mascarar(&saida, self.vars), MAX_EVIDENCIA);
                    let codigo = v.codigo_saida;
                    if tipo.eh_playwright() && codigo == Some(1) && Playwright::nao_chegou_a_testar(&v.saida) {
                        return nao_testado(evidencia, "O Playwright não chegou a testar: veja o motivo na evidência.".into());
                    }
                    if !matches!(codigo, Some(0 | 1)) {
                        let codigo = codigo.map(|c| c.to_string()).unwrap_or_else(|| "nenhum".into());
                        return nao_testado(evidencia, format!("O script não conseguiu testar (código de saída: {codigo})."));
                    }
                    codigos.push(codigo);
                }
                Some(Err(e)) => return nao_testado(evidencia, e.to_string()),
                None => {}
            }
        }
        if codigos[0] != codigos[1] {
            return nao_testado(evidencia, "Script instável: deu um resultado em cada execução, então não prova nada. Teste de novo para o QA reescrever.".into());
        }
        let passou = codigos[0] == Some(0);
        if evidencia.is_empty() {
            evidencia = format!("código de saída {}", if passou { 0 } else { 1 });
        }
        Veredito { status: if passou { StatusCriterio::Passou } else { StatusCriterio::Falhou }, evidencia, aviso: String::new() }
    }

    /// Julga e conta no progresso.
    fn julgar_contando(&self, arquivo: &str, ao_progresso: &mut dyn FnMut(String)) -> Veredito {
        ao_progresso(format!("Rodando o script {arquivo} (2 vezes)"));
        let v = self.julgar(arquivo);
        ao_progresso(match v.status {
            StatusCriterio::Passou => format!("{arquivo}: passou"),
            StatusCriterio::Falhou => format!("{arquivo}: falhou"),
            StatusCriterio::NaoTestado => format!("{arquivo}: não testou. {}", v.aviso),
        });
        v
    }

    /// Confere a resposta do QA antes de ela virar uma rodada: grava e roda o
    /// script de cada critério e troca, no JSON, o que o QA disse pelo que o
    /// script mostrou. No reteste (`retestando`), os critérios que ficaram de fora
    /// e têm script rodam de novo: a correção pode ter quebrado o que passava.
    pub fn conferir_resposta(&self, valor: &mut Value, spec: &Spec, anterior: Option<&RodadaQa>, retestando: bool, ao_progresso: &mut dyn FnMut(String)) {
        let Some(resultados) = valor.get_mut("resultados").and_then(Value::as_array_mut) else { return };
        let mut testados = Vec::new();
        for r in resultados.iter_mut().filter(|r| r.is_object()) {
            let texto = |r: &Value, campo: &str| r[campo].as_str().unwrap_or_default().trim().to_string();
            let id = texto(r, "id");
            testados.push(id.clone());
            // O script dele na rodada anterior, se ainda existir.
            let antes = anterior.and_then(|a| a.resultados.iter().find(|x| x.id == id && !x.script.is_empty()));
            let conteudo_antes = antes.and_then(|x| scripts::ler(&self.pasta(PASTA).ok()?.join(&x.script)));
            let conteudo = r["script"]["conteudo"].as_str().unwrap_or_default().to_string();
            let Some(tipo) = Tipo::do_qa(&texto(&r["script"], "tipo")) else { continue };
            let gravado = match (conteudo.trim().is_empty(), antes, &conteudo_antes) {
                (true, Some(x), Some(_)) => Ok(x.script.clone()),
                (true, ..) => continue, // sem script: vale a evidência que ele mandou
                _ => self.gravar(PASTA, &id, tipo, &conteudo),
            };
            let arquivo = match gravado {
                Ok(a) => a,
                Err(e) => {
                    r["observacao"] = json!(juntar(&texto(r, "observacao"), &format!("O app não conseguiu gravar o script: {e}")));
                    r["status"] = json!(StatusCriterio::NaoTestado);
                    continue;
                }
            };
            let mesmo = conteudo.trim().is_empty() || conteudo_antes.as_deref() == Some(conteudo.as_str());
            let mut v = self.julgar_contando(&arquivo, ao_progresso);
            if v.status == StatusCriterio::Passou && texto(r, "status") == "falhou" {
                // O QA viu a falha, mas o script dele não a pega: não serve de prova.
                r["observacao"] = json!(juntar(&texto(r, "observacao"), &format!("O script {arquivo} passou, então não mostra esta falha: vale o que o QA viu.")));
                continue;
            }
            if let (true, Some(a), Some(x)) = (mesmo, anterior, antes) {
                v.aviso = juntar(&v.aviso, &provou_a_correcao(a, x, v.status));
            }
            r["status"] = json!(v.status);
            r["evidencia"] = json!(v.evidencia);
            r["observacao"] = json!(juntar(&texto(r, "observacao"), &v.aviso));
            r["arquivo_script"] = json!(arquivo);
        }
        let Some(anterior) = anterior.filter(|_| retestando) else { return };
        for r in anterior.resultados.iter().filter(|r| !testados.contains(&r.id) && !r.script.is_empty() && r.ajuste == AjusteCriterio::Nenhum) {
            let r = self.repetir(r, anterior, spec, ao_progresso);
            resultados.push(json!({ "id": r.id, "status": r.status, "como": r.como, "evidencia": r.evidencia, "observacao": r.observacao, "ressalva": r.ressalva, "arquivo_script": r.script }));
        }
    }

    /// Roda de novo o script de um critério que já tinha resultado. A sua marca sai: quem
    /// decide agora é o script. A ressalva fica, se ele passar.
    pub fn repetir(&self, r: &ResultadoCriterio, anterior: &RodadaQa, spec: &Spec, ao_progresso: &mut dyn FnMut(String)) -> ResultadoCriterio {
        let original = r.antes_da_marca.as_deref().unwrap_or(r);
        let mut novo = ResultadoCriterio { como: original.como.clone(), ajuste: AjusteCriterio::Nenhum, nota_ajuste: String::new(), antes_da_marca: None, ..r.clone() };
        let mudou = spec.criterios.iter().find(|k| k.id == r.id).is_some_and(|k| k.texto != r.criterio);
        let v = if mudou {
            Veredito { status: StatusCriterio::NaoTestado, evidencia: String::new(), aviso: "O critério mudou depois do script: peça ao QA para testar de novo.".into() }
        } else {
            self.julgar_contando(&r.script, ao_progresso)
        };
        novo.observacao = juntar(&v.aviso, &provou_a_correcao(anterior, r, v.status));
        novo.status = v.status;
        novo.evidencia = v.evidencia;
        if novo.status != StatusCriterio::Passou {
            novo.ressalva.clear();
        }
        novo
    }

    /// Uma rodada inteira só com os scripts, sem IA. Critério sem script vem da
    /// rodada anterior, a não ser que o código tenha mudado: aí a prova dele, que
    /// foi tirada à mão, não vale mais.
    pub fn repetir_rodada(&self, anterior: &RodadaQa, spec: &Spec, codigo_mudou: bool, ao_progresso: &mut dyn FnMut(String)) -> Vec<ResultadoCriterio> {
        anterior
            .resultados
            .iter()
            .map(|r| {
                if r.ajuste != AjusteCriterio::Nenhum {
                    return saidas::copiar_da_rodada(r, anterior.rodada);
                }
                if !r.script.is_empty() {
                    return self.repetir(r, anterior, spec, ao_progresso);
                }
                if codigo_mudou { sem_prova(r, anterior.rodada) } else { saidas::copiar_da_rodada(r, anterior.rodada) }
            })
            .collect()
    }
}

/// A linha de uma rodada, depois que o código mudou: o que tinha passado precisa de outra prova.
pub fn sem_prova(r: &ResultadoCriterio, rodada: u32) -> ResultadoCriterio {
    let mut copia = saidas::copiar_da_rodada(r, rodada);
    // Nem desfazendo a sua marca a prova velha volta a valer.
    copia.antes_da_marca = r.antes_da_marca.as_ref().map(|o| Box::new(sem_prova(o, rodada)));
    if r.status == StatusCriterio::Passou && r.ajuste == AjusteCriterio::Nenhum {
        copia.antes_da_marca = None;
        copia.status = StatusCriterio::NaoTestado;
        copia.ressalva.clear();
        copia.observacao = if r.script.is_empty() {
            "O código mudou e este critério não tem script: peça ao QA para testar de novo.".into()
        } else {
            "O código mudou depois deste teste: rode o script de novo.".into()
        };
    }
    copia
}

/// A rodada que você abre ao marcar um critério depois de o código mudar.
pub fn depois_da_mudanca(anterior: &RodadaQa) -> Vec<ResultadoCriterio> {
    anterior.resultados.iter().map(|r| sem_prova(r, anterior.rodada)).collect()
}

/// O mesmo script falhava e agora passa: é a prova de que a correção funciona.
fn provou_a_correcao(anterior: &RodadaQa, antes: &ResultadoCriterio, agora: StatusCriterio) -> String {
    if antes.status == StatusCriterio::Falhou && agora == StatusCriterio::Passou {
        format!("Este mesmo script falhou na rodada {} e agora passa.", anterior.rodada)
    } else {
        String::new()
    }
}

fn juntar(a: &str, b: &str) -> String {
    [a.trim(), b.trim()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod testes {
    // Os scripts dos testes são `.sh`, que o app não roda no Windows.
    #[cfg(not(windows))]
    mod rodando {
        use super::super::*;
        use std::path::PathBuf;
        use crate::ambiente::Variavel;
        use crate::modelo::Task;

        /// Um projeto preparado, com uma pasta de task, apagado no fim.
        struct Cenario(PathBuf);
        impl Cenario {
            fn novo(nome: &str) -> Self {
                let dir = std::env::temp_dir().join(format!("crivo-scripts-{nome}-{}", std::process::id()));
                let _ = std::fs::remove_dir_all(&dir);
                std::fs::create_dir_all(&dir).unwrap();
                Cenario(dir)
            }
        }
        impl Drop for Cenario {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }

        fn spec() -> Spec {
            crate::spec::analisar("# T\n\n## Critérios de aceite\n- CA-01: Dado a, quando b, então c\n- CA-02: Dado d, quando e, então f\n")
        }

        fn resposta(itens: &[(&str, &str, &str)]) -> Value {
            let itens: Vec<Value> = itens
                .iter()
                .map(|(id, status, script)| json!({"id": id, "status": status, "como": "script", "evidencia": "o que o QA disse", "observacao": "", "script": {"tipo": if script.is_empty() { "nenhum" } else { "sh" }, "conteudo": script}}))
                .collect();
            json!({ "resultados": itens, "perguntas": [] })
        }

        /// Confere a resposta e aplica, como o `fluxo::executar`.
        fn rodada(c: &Cenario, task: &mut Task, acao: crate::prompts::Acao, mut valor: Value, vars: &[Variavel]) {
            let r = Rodador { projeto: &c.0, codigo: &c.0, playwright: None, task_id: "001-x", vars, ao_iniciar: &|_| {}, deve_parar: &|| false };
            r.conferir_resposta(&mut valor, &spec(), task.qa.last(), acao == crate::prompts::Acao::RetestarQa, &mut |_| {});
            saidas::aplicar(acao, &valor, task, &spec()).unwrap();
        }

        #[test]
        fn quem_decide_e_o_codigo_de_saida_e_nao_o_agente() {
            let c = Cenario::novo("codigo");
            let mut t = Task { id: "001-x".into(), ..Default::default() };
            // O QA disse que os dois passaram; o segundo script falha.
            rodada(&c, &mut t, crate::prompts::Acao::Qa, resposta(&[("CA-01", "passou", "echo frete 0"), ("CA-02", "passou", "echo esperado 0, veio 15; exit 1")]), &[]);
            let r = &t.qa[0].resultados;
            assert_eq!((r[0].status, r[0].evidencia.as_str(), r[0].script.as_str()), (StatusCriterio::Passou, "frete 0", "ca-01.sh"));
            assert_eq!((r[1].status, r[1].evidencia.as_str()), (StatusCriterio::Falhou, "esperado 0, veio 15"));
            assert!(c.0.join(".memoria/tasks/001-x/testes/ca-02.sh").is_file());
            assert!(t.historico.is_empty() && crate::prompts::bloco_scripts(&t, false).contains("CA-02: `.memoria/tasks/001-x/testes/ca-02.sh` (falhou"));
        }

        /// Precisa de uma pasta com o `@playwright/test` e o navegador dele instalados:
        /// CRIVO_TESTE_PLAYWRIGHT=<pasta> cargo test playwright_de_verdade -- --ignored
        #[test]
        #[ignore = "abre o navegador do Playwright"]
        fn playwright_de_verdade() {
            let pasta = std::path::PathBuf::from(std::env::var("CRIVO_TESTE_PLAYWRIGHT").expect("diga a pasta em CRIVO_TESTE_PLAYWRIGHT"));
            let c = Cenario::novo("playwright");
            let mut membros = crate::multiprojeto::membros(&c.0, &Task::default());
            membros[0].casa = pasta;
            let r = Rodador { projeto: &c.0, codigo: &c.0, playwright: Playwright::achar(&c.0, &membros, ""), task_id: "001-x", vars: &[], ao_iniciar: &|_| {}, deve_parar: &|| false };
            assert!(r.playwright.is_some());
            let teste = |texto: &str| format!("import {{ test, expect }} from '@playwright/test';\ntest('t', async ({{ page }}) => {{\n  await page.setContent('<p id=x>vazio</p>');\n  await expect(page.locator('#x')).toHaveText('{texto}', {{ timeout: 1000 }});\n}});\n");
            let item = |id: &str, texto: String| json!({"id": id, "status": "passou", "como": "tela", "evidencia": "", "observacao": "", "script": {"tipo": "playwright", "conteudo": texto}});
            let mut valor = json!({ "resultados": [item("CA-01", teste("vazio")), item("CA-02", teste("cheio"))], "perguntas": [] });
            r.conferir_resposta(&mut valor, &spec(), None, false, &mut |_| {});
            let mut t = Task { id: "001-x".into(), ..Default::default() };
            saidas::aplicar(crate::prompts::Acao::Qa, &valor, &mut t, &spec()).unwrap();
            let q = &t.qa[0].resultados;
            assert!(q[1].evidencia.contains("Expected: \"cheio\"") && q[1].evidencia.contains("Received: \"vazio\""), "{}", q[1].evidencia);
            assert_eq!((q[0].status, q[0].script.as_str()), (StatusCriterio::Passou, "ca-01.spec.ts"));
            assert_eq!(q[1].status, StatusCriterio::Falhou, "o QA disse que passou; o teste não");
            // Um arquivo quebrado não reprova o critério.
            let mut valor = json!({ "resultados": [item("CA-01", "import { test } from '@playwright/test'; test('t', (".into())], "perguntas": [] });
            r.conferir_resposta(&mut valor, &spec(), None, false, &mut |_| {});
            assert_eq!(valor["resultados"][0]["status"], "nao_testado", "{valor}");
        }

        #[test]
        fn instavel_quebrado_e_parado_nao_provam_nada() {
            let c = Cenario::novo("instavel");
            let mut t = Task { id: "001-x".into(), ..Default::default() };
            // Passa na primeira e falha na segunda; e um erro do próprio script (código 2).
            rodada(&c, &mut t, crate::prompts::Acao::Qa, resposta(&[("CA-01", "passou", "test -f vez && exit 1; touch vez"), ("CA-02", "passou", "exit 2")]), &[]);
            let r = &t.qa[0].resultados;
            assert_eq!(r[0].status, StatusCriterio::NaoTestado);
            assert!(r[0].observacao.contains("instável"), "{}", r[0].observacao);
            assert_eq!(r[1].status, StatusCriterio::NaoTestado);
            assert!(r[1].observacao.contains("código de saída: 2"), "{}", r[1].observacao);

            let parado = Rodador { projeto: &c.0, codigo: &c.0, playwright: None, task_id: "001-x", vars: &[], ao_iniciar: &|_| {}, deve_parar: &|| true };
            let v = parado.julgar("ca-02.sh");
            assert!(v.status == StatusCriterio::NaoTestado && v.aviso.contains("parou"));
        }

        #[test]
        fn script_que_nao_pega_a_falha_do_qa_e_descartado() {
            let c = Cenario::novo("diverge");
            let mut t = Task { id: "001-x".into(), ..Default::default() };
            rodada(&c, &mut t, crate::prompts::Acao::Qa, resposta(&[("CA-01", "falhou", "exit 0"), ("CA-02", "passou", "")]), &[]);
            let r = &t.qa[0].resultados;
            assert_eq!((r[0].status, r[0].script.as_str(), r[0].evidencia.as_str()), (StatusCriterio::Falhou, "", "o que o QA disse"));
            assert!(r[0].observacao.contains("vale o que o QA viu"));
            // Sem script (ex.: conferido no navegador): vale a evidência do QA.
            assert_eq!((r[1].status, r[1].evidencia.as_str()), (StatusCriterio::Passou, "o que o QA disse"));
        }

        #[test]
        fn depois_da_correcao_o_mesmo_script_prova_e_pega_regressao() {
            let c = Cenario::novo("correcao");
            let mut t = Task { id: "001-x".into(), ..Default::default() };
            // CA-01 depende de `velho` existir; CA-02, de `corrigido`.
            std::fs::write(c.0.join("velho"), "").unwrap();
            rodada(&c, &mut t, crate::prompts::Acao::Qa, resposta(&[("CA-01", "passou", "test -f velho"), ("CA-02", "falhou", "test -f corrigido")]), &[]);
            assert_eq!(t.qa[0].resultados[1].status, StatusCriterio::Falhou);

            // A correção resolve um e quebra o outro. O QA só retesta o CA-02, com o script de antes.
            std::fs::write(c.0.join("corrigido"), "").unwrap();
            std::fs::remove_file(c.0.join("velho")).unwrap();
            let mut valor = resposta(&[("CA-02", "passou", "")]);
            valor["resultados"][0]["script"]["tipo"] = json!("sh");
            rodada(&c, &mut t, crate::prompts::Acao::RetestarQa, valor, &[]);
            let r = &t.qa[1].resultados;
            assert_eq!((r[0].id.as_str(), r[0].status), ("CA-01", StatusCriterio::Falhou), "a correção quebrou o que passava");
            assert_eq!(r[1].status, StatusCriterio::Passou);
            assert!(r[1].observacao.contains("falhou na rodada 1 e agora passa"), "{}", r[1].observacao);
        }

        #[test]
        fn rodada_sem_ia_so_confia_no_que_tem_script() {
            let c = Cenario::novo("semia");
            let mut t = Task { id: "001-x".into(), ..Default::default() };
            rodada(&c, &mut t, crate::prompts::Acao::Qa, resposta(&[("CA-01", "passou", "exit 0"), ("CA-02", "passou", "")]), &[]);
            let r = Rodador { projeto: &c.0, codigo: &c.0, playwright: None, task_id: "001-x", vars: &[], ao_iniciar: &|_| {}, deve_parar: &|| false };
            let igual = r.repetir_rodada(&t.qa[0], &spec(), false, &mut |_| {});
            assert!(igual.iter().all(|r| r.status == StatusCriterio::Passou));
            let mudou = r.repetir_rodada(&t.qa[0], &spec(), true, &mut |_| {});
            assert_eq!((mudou[0].status, mudou[1].status), (StatusCriterio::Passou, StatusCriterio::NaoTestado));
            // O critério foi reescrito: o script prova o texto antigo.
            let outra = crate::spec::analisar("# T\n\n## Critérios de aceite\n- CA-01: Outra coisa\n");
            assert_eq!(r.repetir_rodada(&t.qa[0], &outra, false, &mut |_| {})[0].status, StatusCriterio::NaoTestado);
        }

        #[test]
        fn recebe_o_ambiente_da_task_e_a_saida_sai_mascarada() {
            let c = Cenario::novo("segredo");
            let mut t = Task { id: "001-x".into(), ..Default::default() };
            let vars = [Variavel { nome: "SENHA".into(), valor: "s3nh4-secreta".into(), segredo: true }];
            rodada(&c, &mut t, crate::prompts::Acao::Qa, resposta(&[("CA-01", "passou", "echo \"$SENHA $TZ\"")]), &vars);
            assert_eq!(t.qa[0].resultados[0].evidencia, "‹SENHA› UTC");
        }
    }
}
