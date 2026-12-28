//! A task em dia com o código que a branch já tem.
//!
//! O código às vezes chega antes da task: você já vinha desenvolvendo, ou adiantou uma
//! parte à mão. O Conferente lê o diff e propõe, numa execução só, a spec, o plano e
//! quanto de cada critério já está feito (`saidas.rs`). Aqui a proposta entra na task.
//!
//! Ela anda até o Implementar, no máximo, e só pelos gates que passam. Ler o código não
//! prova que ele funciona: os testes, a revisão e o QA continuam os mesmos.

use std::path::Path;

use super::avaliar_gate;
use super::decisoes::com_respostas;
use crate::erro::Resultado;
use crate::modelo::{agora, CriterioNoCodigo, Etapa, ProgressoDaBranch, RelatoImplementacao, SituacaoNoCodigo, Task};
use crate::{armazem, diff, multiprojeto, spec};

/// Quantos arquivos o relato cita: a lista inteira está em "Mudanças no código".
const ARQUIVOS_NO_RELATO: usize = 40;

/// Grava a spec com o plano (o seu clique é o aprovo dele), o relato do que já está feito
/// e avança enquanto os gates passam.
pub(super) fn aplicar(projeto: &Path, task: &mut Task, p: ProgressoDaBranch) -> Resultado<()> {
    let texto = com_respostas(&p.texto, task);
    armazem::gravar_spec(projeto, &task.id, &texto)?;
    task.plano_aprovado = !task.pequena;
    let feitos = p.criterios.iter().filter(|c| c.situacao == SituacaoNoCodigo::Feito).count();
    task.registrar(format!("Task atualizada pelo código da branch: {feitos} de {} critério(s) já feitos.", p.criterios.len()));
    task.implementacao = Some(RelatoImplementacao {
        resumo: p.resumo,
        arquivos_alterados: arquivos(projeto, task),
        pendencias: p.criterios.iter().filter(|c| c.situacao != SituacaoNoCodigo::Feito).map(pendencia).collect(),
        da_branch: true,
        em: agora(),
        ..Default::default()
    });

    let spec = spec::analisar(&texto);
    while task.etapa < Etapa::Implementar && avaliar_gate(projeto, task, &spec)?.passou {
        let Some(proxima) = task.proxima_etapa() else { break };
        task.registrar(format!("{} → {}.", task.etapa.nome(), proxima.nome()));
        task.etapa = proxima;
    }
    Ok(())
}

/// "CA-02: falta validar o limite".
fn pendencia(c: &CriterioNoCodigo) -> String {
    let falta = if c.falta.trim().is_empty() { &c.criterio } else { &c.falta };
    format!("{}: {}", c.id, falta.trim())
}

/// Os arquivos vêm do Git, e não do que o agente disse.
fn arquivos(projeto: &Path, task: &Task) -> Vec<String> {
    let lista = diff::da_task(&multiprojeto::membros(projeto, task), &[]).arquivos;
    let varios = !task.projetos.is_empty();
    lista.into_iter().take(ARQUIVOS_NO_RELATO).map(|a| if varios { format!("{}/{}", a.projeto_nome, a.caminho) } else { a.caminho }).collect()
}

#[cfg(not(windows))]
#[cfg(test)]
mod testes {
    use crate::fluxo::apoio::*;
    use serde_json::{json, Value};

    const SPEC: &str = "# Soma\n\n## Objetivo\nSomar dois números e mostrar o total na tela.\n\n## Critérios de aceite\n- CA-01: Dado dois números, quando soma, então mostra o total\n- CA-02: Dado um texto, quando soma, então mostra um erro\n";
    const PLANO: &str = "### Testes por critério\n| Critério | Como verificar |\n|---|---|\n| CA-01 | grep |\n| CA-02 | grep |";

    fn resposta() -> Value {
        json!({
            "spec": SPEC, "mudancas": ["CA-02 é novo"], "plano": PLANO, "resumo": "A soma já funciona.", "perguntas": [],
            "criterios": [{ "id": "CA-01", "situacao": "feito", "onde": "soma.txt", "falta": "" }, { "id": "CA-02", "situacao": "parcial", "onde": "", "falta": "não valida texto" }]
        })
    }

    /// Uma task em Especificar numa branch que já tem código.
    fn com_codigo(nome: &str) -> (ProjetoTeste, String) {
        let (p, id) = projeto_com_teste(nome);
        p.mudar(&id, |t| t.etapa = Etapa::Especificar);
        std::fs::write(p.0.join("soma.txt"), "certo\nmais uma linha\n").unwrap();
        (p, id)
    }

    #[test]
    fn um_pedido_so_leva_a_task_ate_o_implementar() {
        let (p, id) = com_codigo("progresso");
        assert_eq!(abrir_task(&p.0, &id).unwrap().arquivos_na_branch, 1);
        p.mudar(&id, |t| t.etapa = Etapa::Implementar);
        assert_eq!(abrir_task(&p.0, &id).unwrap().arquivos_na_branch, 1, "ninguém implementou pelo app ainda");
        p.mudar(&id, |t| t.etapa = Etapa::Especificar);

        let v = agente(&p, &id, Acao::Atualizar, ":", resposta());
        assert!(matches!(v.task.proposta, Some(Proposta::Progresso(_))));
        assert!(v.task.etapa == Etapa::Especificar && v.task.implementacao.is_none(), "nada muda antes do seu clique");
        assert!(!v.spec_md.contains("CA-02"));

        let v = aplicar_proposta(&p.0, &id).unwrap();
        assert_eq!(v.task.etapa, Etapa::Implementar);
        assert!(v.task.plano_aprovado && v.spec_md.contains("CA-02") && v.spec_md.contains("### Testes por critério"));
        assert_eq!(v.arquivos_na_branch, 0, "já foi lido");
        let r = v.task.implementacao.as_ref().unwrap();
        assert!(r.da_branch && r.arquivos_alterados == ["soma.txt"]);
        assert_eq!(r.pendencias, ["CA-02: não valida texto"]);
        // Ler o código não é prova: os testes do projeto ainda precisam rodar.
        assert!(!v.gate.passou && v.gate.falta_verificar && v.task.verificacao.is_none());
        assert_eq!(v.task.execucoes.len(), 1);

        // O que falta vai para o Desenvolvedor, e o relato dele toma o lugar.
        let v = agente(&p, &id, Acao::Implementar, "cat > /dev/null", relato());
        assert!(!v.task.implementacao.unwrap().da_branch);
    }

    #[test]
    fn para_no_gate_que_nao_passa() {
        let (p, id) = com_codigo("progresso-gate");
        let mut com_duvida = resposta();
        com_duvida["perguntas"] = json!([{ "texto": "O erro aparece onde?", "motivo": "muda a tela", "opcoes": [] }]);
        agente(&p, &id, Acao::Atualizar, ":", com_duvida);
        let v = aplicar_proposta(&p.0, &id).unwrap();
        assert_eq!(v.task.etapa, Etapa::Especificar, "a pergunta espera você");
        assert!(v.task.plano_aprovado && v.task.implementacao.is_some());
    }

    #[test]
    fn task_pequena_nao_ganha_plano() {
        let (p, id) = com_codigo("progresso-pequena");
        p.mudar(&id, |t| t.pequena = true);
        let mut r = resposta();
        r["plano"] = json!("");
        agente(&p, &id, Acao::Atualizar, ":", r);
        let v = aplicar_proposta(&p.0, &id).unwrap();
        assert!(v.task.etapa == Etapa::Implementar && !v.spec_md.contains("## Plano"));
    }

    #[test]
    fn o_criterio_que_ele_esqueceu_nao_conta_como_feito() {
        let (p, id) = com_codigo("progresso-esqueceu");
        let mut r = resposta();
        r["criterios"].as_array_mut().unwrap().pop();
        let v = agente(&p, &id, Acao::Atualizar, ":", r);
        let Some(Proposta::Progresso(p)) = v.task.proposta else { panic!("esperava o progresso") };
        assert_eq!((p.criterios[1].id.as_str(), p.criterios[1].situacao), ("CA-02", SituacaoNoCodigo::Falta));
    }

    #[test]
    fn sem_codigo_novo_nao_gasta_token() {
        let (p, id) = projeto_com_teste("progresso-vazio");
        p.mudar(&id, |t| t.etapa = Etapa::Especificar);
        assert_eq!(abrir_task(&p.0, &id).unwrap().arquivos_na_branch, 0);
        let erro = executar(&p.0, &p.0, &id, Acao::Atualizar, "", &Mudo).unwrap_err().to_string();
        assert!(erro.contains("Não há código novo em relação a `main`"), "{erro}");
        assert!(p.task(&id).execucoes.is_empty());
    }
}
