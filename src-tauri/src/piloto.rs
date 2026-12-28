//! O piloto automático: faz o próximo passo da task enquanto os gates passam e para
//! no primeiro que precisa de você. Só roda quando você clica, e não decide nada que
//! é seu: não escreve a spec, não aprova o plano, não aceita nem descarta achado,
//! não responde pergunta e não conclui a task.
//!
//! Cada ação roda no máximo uma vez por partida: se ela não resolveu, repetir sozinho
//! só gastaria mais.

use crate::gates::Gate;
use crate::modelo::{Etapa, Task};
use crate::prompts::Acao;

/// Um passo que o app faz sem você.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Passo {
    Avancar,
    Rodar(Acao),
    Verificar,
    RepetirScripts,
}

/// O próximo passo, ou por que parar. `feitos`: o que já rodou nesta partida.
/// `tem_plano`: a spec tem um plano escrito.
pub fn proximo(task: &Task, gate: &Gate, tem_plano: bool, feitos: &[Passo]) -> Result<Passo, &'static str> {
    if task.perguntas_abertas() > 0 {
        return Err("um agente tem uma pergunta para você");
    }
    if task.proposta.is_some() {
        return Err("há uma proposta esperando você");
    }
    // A branch já tinha uma parte: os testes passarem não diz que os critérios estão todos lá.
    if task.etapa == Etapa::Implementar && task.implementacao.as_ref().is_some_and(|i| i.da_branch && !i.pendencias.is_empty()) {
        return Ok(Passo::Rodar(Acao::Implementar));
    }
    if gate.passou {
        return match task.etapa {
            Etapa::Qa => Err("tudo passou: confira as evidências e conclua a task"),
            Etapa::Concluida => Err("a task já terminou"),
            _ => Ok(Passo::Avancar),
        };
    }
    let passo = match task.etapa {
        Etapa::Especificar => return Err("a spec precisa de você"),
        Etapa::Concluida => return Err("a task já terminou"),
        Etapa::Planejar if !tem_plano => Passo::Rodar(Acao::Planejar),
        Etapa::Planejar => return Err("o plano espera a sua aprovação"),
        Etapa::Implementar if task.implementacao.is_none() => Passo::Rodar(Acao::Implementar),
        // Falhou no código de agora: tentar corrigir uma vez é barato.
        _ if gate.falta_verificar => match &task.verificacao {
            Some(v) if !v.ok && !gate.verificacao_velha => Passo::Rodar(Acao::CorrigirVerificacao),
            _ => Passo::Verificar,
        },
        Etapa::Revisar if task.revisoes.is_empty() => Passo::Rodar(Acao::Revisar),
        Etapa::Revisar => return Err("a revisão tem achados para você decidir"),
        Etapa::Qa if task.qa.is_empty() => Passo::Rodar(Acao::Qa),
        Etapa::Qa if gate.qa_velho => Passo::RepetirScripts,
        Etapa::Qa => return Err("o QA tem critérios que não passaram"),
        Etapa::Implementar => return Err("o gate não passou"),
    };
    if feitos.contains(&passo) {
        return Err("o gate não passou");
    }
    Ok(passo)
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::modelo::{Proposta, RelatoImplementacao, Verificacao};

    fn gate(etapa: Etapa, passou: bool, falta_verificar: bool) -> Gate {
        Gate { etapa, passou, checagens: Vec::new(), falta_verificar, verificacao_velha: false, qa_velho: false }
    }

    fn task(etapa: Etapa) -> Task {
        Task { etapa, ..Default::default() }
    }

    #[test]
    fn avanca_com_o_gate_e_nunca_conclui() {
        assert_eq!(proximo(&task(Etapa::Especificar), &gate(Etapa::Especificar, true, false), false, &[]), Ok(Passo::Avancar));
        assert!(proximo(&task(Etapa::Especificar), &gate(Etapa::Especificar, false, false), false, &[]).is_err());
        assert!(proximo(&task(Etapa::Qa), &gate(Etapa::Qa, true, false), false, &[]).is_err());
    }

    #[test]
    fn o_que_e_seu_para() {
        let g = gate(Etapa::Planejar, true, false);
        let com_proposta = Task { proposta: Some(Proposta::Plano { texto: "x".into() }), ..task(Etapa::Planejar) };
        assert!(proximo(&com_proposta, &g, true, &[]).is_err());
        let com_pergunta = Task { perguntas: vec![serde_json::from_value(serde_json::json!({ "id": "Q1", "papel": "especificador", "etapa": "planejar", "criada_em": "", "texto": "?" })).unwrap()], ..task(Etapa::Planejar) };
        assert!(proximo(&com_pergunta, &g, true, &[]).is_err());
        assert!(proximo(&task(Etapa::Planejar), &gate(Etapa::Planejar, false, false), true, &[]).is_err(), "o plano é você que aprova");
    }

    #[test]
    fn corrige_os_testes_uma_vez_so() {
        let mut t = task(Etapa::Implementar);
        let g = gate(Etapa::Implementar, false, true);
        assert_eq!(proximo(&t, &g, true, &[]), Ok(Passo::Rodar(Acao::Implementar)));
        t.implementacao = Some(RelatoImplementacao::default());
        assert_eq!(proximo(&t, &g, true, &[]), Ok(Passo::Verificar));
        t.verificacao = Some(Verificacao { ok: false, ..Default::default() });
        let corrigir = Passo::Rodar(Acao::CorrigirVerificacao);
        assert_eq!(proximo(&t, &g, true, &[]), Ok(corrigir));
        assert!(proximo(&t, &g, true, &[corrigir]).is_err());
    }

    #[test]
    fn o_que_falta_na_branch_vem_antes_dos_testes() {
        let relato = |pendencias| Some(RelatoImplementacao { da_branch: true, pendencias, ..Default::default() });
        let mut t = Task { implementacao: relato(vec!["CA-02: falta".into()]), ..task(Etapa::Implementar) };
        assert_eq!(proximo(&t, &gate(Etapa::Implementar, true, false), true, &[]), Ok(Passo::Rodar(Acao::Implementar)));
        t.implementacao = relato(vec![]);
        assert_eq!(proximo(&t, &gate(Etapa::Implementar, false, true), true, &[]), Ok(Passo::Verificar));
    }

    #[test]
    fn revisa_e_testa() {
        assert_eq!(proximo(&task(Etapa::Revisar), &gate(Etapa::Revisar, false, false), true, &[]), Ok(Passo::Rodar(Acao::Revisar)));
        assert_eq!(proximo(&task(Etapa::Qa), &gate(Etapa::Qa, false, false), true, &[]), Ok(Passo::Rodar(Acao::Qa)));
        assert!(proximo(&task(Etapa::Qa), &gate(Etapa::Qa, false, false), true, &[Passo::Rodar(Acao::Qa)]).is_err());
    }
}
