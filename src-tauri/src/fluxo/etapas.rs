//! Andar pelas etapas: avançar, voltar, reiniciar e o piloto automático.

use std::path::Path;

use super::{avaliar_gate, executar, gravar, modelo_da_spec, rodar_scripts_qa, rodar_verificacao, visao, VisaoTask};
use crate::andamento::Andamento;
use crate::erro::Resultado;
use crate::gates::Nivel;
use crate::modelo::Etapa;
use crate::piloto::{self, Passo};
use crate::{armazem, copia, equipe, multiprojeto, regra, reinicio, spec, voltar_atras};

/// Vai para a próxima etapa. Sem passar no gate, só com justificativa (que fica
/// no histórico: pular um gate é uma decisão sua, e fica registrada).
pub fn avancar(projeto: &Path, id: &str, justificativa: &str) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    let proxima = task.proxima_etapa().ok_or_else(|| regra!("A task já está concluída."))?;
    let gate = avaliar_gate(projeto, &task, &spec::analisar(&armazem::ler_spec(projeto, id)?))?;
    let (de, para, motivo) = (task.etapa.nome(), proxima.nome(), justificativa.trim());
    if gate.passou {
        task.registrar(format!("{de} → {para}."));
    } else {
        if motivo.is_empty() {
            return Err(regra!("O gate de {de} não passou. Para avançar mesmo assim, escreva o motivo."));
        }
        let falhas: Vec<&str> = gate.checagens.iter().filter(|c| !c.ok && c.nivel == Nivel::Bloqueia).map(|c| c.descricao.as_str()).collect();
        task.registrar(format!("{de} → {para} SEM passar no gate ({}). Motivo: {motivo}", falhas.join("; ")));
    }
    // Proposta é da etapa: não faz sentido levá-la para a próxima.
    if task.proposta.take().is_some() {
        task.registrar("Proposta pendente descartada ao avançar.");
    }
    task.etapa = proxima;
    if proxima == Etapa::Concluida {
        voltar_atras::esquecer(projeto, id); // o código agora é com você e o Git
    }
    gravar(projeto, task)
}

/// Volta para a etapa anterior.
pub fn voltar(projeto: &Path, id: &str) -> Resultado<VisaoTask> {
    let anterior = armazem::ler_task(projeto, id)?.etapa_anterior().ok_or_else(|| regra!("A task já está na primeira etapa."))?;
    voltar_para(projeto, id, anterior)
}

/// Volta a task direto para uma etapa anterior (clicando na barra de etapas),
/// com uma linha só no histórico. As etapas seguintes vão precisar passar de
/// novo pelos seus gates.
pub fn voltar_para(projeto: &Path, id: &str, etapa: Etapa) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    if etapa >= task.etapa {
        return Err(regra!("Só dá para voltar para uma etapa anterior à atual ({}).", task.etapa.nome()));
    }
    if task.pequena && etapa == Etapa::Planejar {
        return Err(regra!("Uma task pequena não tem a etapa Planejar. Volte para Especificar e desmarque \"Task pequena\"."));
    }
    task.registrar(format!("Voltou de {} para {}.", task.etapa.nome(), etapa.nome()));
    task.proposta = None;
    task.etapa = etapa;
    gravar(projeto, task)
}

pub fn aprovar_plano(projeto: &Path, id: &str, aprovado: bool) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    task.plano_aprovado = aprovado;
    task.registrar(if aprovado { "Plano aprovado." } else { "Aprovação do plano retirada." });
    gravar(projeto, task)
}

/// Reinicia a partir de `etapa` (`reinicio.rs`): a task volta para lá, e o que ela e as
/// seguintes produziram sai. Desde Especificar, é a task inteira. Dá para desfazer.
///
/// `com_codigo`: os arquivos que o Desenvolvedor mudou voltam ao que eram antes dele.
/// `spec_do_zero`: a spec volta ao modelo em branco (só desde Especificar).
pub fn reiniciar(projeto: &Path, id: &str, etapa: Etapa, com_codigo: bool, spec_do_zero: bool) -> Resultado<VisaoTask> {
    let antes = armazem::ler_task(projeto, id)?;
    if etapa > antes.etapa {
        return Err(regra!("{} ainda não foi feita: não há o que reiniciar.", etapa.nome()));
    }
    if etapa == Etapa::Concluida || (antes.pequena && etapa == Etapa::Planejar) {
        return Err(regra!("Esta task não recomeça em {}: escolha outra etapa.", etapa.nome()));
    }
    if com_codigo && etapa > Etapa::Implementar {
        return Err(regra!("O código só volta reiniciando em Implementar ou antes."));
    }
    let spec = armazem::ler_spec(projeto, id)?;
    let mut task = antes.clone();
    reinicio::limpar(&mut task, etapa);
    let spec_nova = if spec_do_zero && etapa == Etapa::Especificar {
        // Sem os critérios, as respostas e os rejects não têm mais a que se referir.
        task.perguntas.clear();
        task.rejects.clear();
        modelo_da_spec(&task)
    } else if etapa <= Etapa::Planejar && !spec::analisar(&spec).texto_da_secao(spec::PLANO).is_empty() {
        spec::substituir_secao(&spec, "Plano", "")
    } else {
        spec.clone()
    };
    task.registrar(if etapa == Etapa::Especificar { "Task reiniciada.".to_string() } else { format!("Reiniciada a partir de {}.", etapa.nome()) });

    // O código primeiro: se ele não puder voltar, nada muda.
    let mut voltaram = 0;
    if com_codigo {
        copia::conferir(&antes)?;
        let pastas = multiprojeto::pastas_com_codigo(&multiprojeto::membros(projeto, &antes));
        voltaram = voltar_atras::voltar_ao_inicio(projeto, id, &pastas, antes.implementacao.clone())?;
        task.codigo_alterado_em = None;
        task.registrar(format!("O código voltou ao que era antes da implementação: {voltaram} arquivo(s)."));
    }
    reinicio::gravar(projeto, antes, spec, &task, &spec_nova, voltaram > 0)?;
    visao(projeto, task)
}

/// Desfaz o último reinício, se nada aconteceu depois dele.
pub fn desfazer_reinicio(projeto: &Path, id: &str) -> Resultado<VisaoTask> {
    let task = armazem::ler_task(projeto, id)?;
    let spec = armazem::ler_spec(projeto, id)?;
    let antes = reinicio::desfazer(projeto, &task, &spec, |com_codigo| voltar_atras::desfazer_volta_ao_inicio(projeto, id, com_codigo))?;
    visao(projeto, antes.ok_or_else(|| regra!("Não dá mais para desfazer o reinício: a task já andou depois dele."))?)
}

/// O piloto automático: faz o próximo passo enquanto os gates passam e para no
/// primeiro que precisa de você (piloto.rs diz qual é). O motivo fica no histórico.
pub fn seguir_sozinho(projeto: &Path, dir_app: &Path, id: &str, andamento: &dyn Andamento) -> Resultado<VisaoTask> {
    let encerrar = |motivo: &str| -> Resultado<VisaoTask> {
        let mut task = armazem::ler_task(projeto, id)?;
        task.registrar(format!("Piloto automático parou: {motivo}."));
        gravar(projeto, task)
    };
    let mut feitos: Vec<Passo> = Vec::new();
    loop {
        if andamento.parou() {
            return encerrar("você parou");
        }
        let task = armazem::ler_task(projeto, id)?;
        let spec = spec::analisar(&armazem::ler_spec(projeto, id)?);
        let gate = avaliar_gate(projeto, &task, &spec)?;
        let passo = match piloto::proximo(&task, &gate, !spec.texto_da_secao(spec::PLANO).is_empty(), &feitos) {
            Ok(p) => p,
            Err(motivo) => {
                andamento.conta(format!("Piloto automático parou: {motivo}."));
                return encerrar(motivo);
            }
        };
        if let Err(e) = dar_o_passo(projeto, dir_app, id, passo, andamento) {
            encerrar(if andamento.parou() { "você parou" } else { "o último passo falhou" })?;
            return Err(e);
        }
        if passo != Passo::Avancar {
            feitos.push(passo);
        }
    }
}

fn dar_o_passo(projeto: &Path, dir_app: &Path, id: &str, passo: Passo, andamento: &dyn Andamento) -> Resultado<()> {
    match passo {
        Passo::Avancar => {
            let v = avancar(projeto, id, "")?;
            andamento.conta(format!("O gate passou: agora em {}.", v.task.etapa.nome()));
        }
        Passo::Rodar(acao) => {
            andamento.conta(format!("Próximo passo: {}.", equipe::perfil(acao.papel()).nome));
            executar(projeto, dir_app, id, acao, "", andamento)?;
        }
        Passo::Verificar => {
            andamento.conta("Próximo passo: rodar a verificação.".into());
            rodar_verificacao(projeto, id, andamento)?;
        }
        Passo::RepetirScripts => {
            andamento.conta("Próximo passo: rodar de novo os scripts do QA.".into());
            rodar_scripts_qa(projeto, id, "", andamento)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use crate::fluxo::apoio::*;

    #[test]
    fn task_pequena_vai_de_especificar_direto_para_implementar() {
        let p = ProjetoTeste::novo("pequena");
        let id = criar_task(&p.0, "Trocar um texto").unwrap().task.id;
        // Spec em branco: o modelo acompanha o tamanho, na ida e na volta.
        assert!(!definir_pequena(&p.0, &id, true).unwrap().spec_md.contains("## Plano"));
        assert!(definir_pequena(&p.0, &id, false).unwrap().spec_md.contains("## Plano"));
        // Com texto seu, a spec não muda.
        let texto = "# Trocar um texto\n\n## Objetivo\nO botão diz Salvar.\n\n## Critérios de aceite\n- CA-01: Dado o formulário, quando abre, então o botão mostra Salvar\n";
        salvar_spec(&p.0, &id, texto).unwrap();
        assert_eq!(definir_pequena(&p.0, &id, true).unwrap().spec_md, texto);

        let v = avancar(&p.0, &id, "").unwrap();
        assert_eq!(v.task.etapa, Etapa::Implementar);
        assert!(definir_pequena(&p.0, &id, false).is_err(), "o tamanho só muda em Especificar");
        assert!(voltar_para(&p.0, &id, Etapa::Planejar).is_err());
        assert_eq!(voltar(&p.0, &id).unwrap().task.etapa, Etapa::Especificar);
        definir_pequena(&p.0, &id, false).unwrap();
        assert_eq!(avancar(&p.0, &id, "").unwrap().task.etapa, Etapa::Planejar);
    }

    #[test]
    fn avancar_sem_gate_exige_motivo_e_registra() {
        let p = ProjetoTeste::novo("avancar");
        let id = criar_task(&p.0, "X").unwrap().task.id;
        assert!(avancar(&p.0, &id, "").is_err());
        let v = avancar(&p.0, &id, "spike, sem critério ainda").unwrap();
        assert_eq!(v.task.etapa, Etapa::Planejar);
        assert!(v.task.historico.last().unwrap().texto.contains("SEM passar no gate"));
    }

    #[test]
    fn ver_uma_etapa_passada_nao_muda_a_task_e_voltar_para_pula_direto() {
        let p = ProjetoTeste::novo("navegar");
        let id = criar_task(&p.0, "X").unwrap().task.id;
        for _ in 0..3 {
            avancar(&p.0, &id, "teste").unwrap();
        }
        assert_eq!(p.task(&id).etapa, Etapa::Revisar);

        // Ver Planejar: a visão vem com a etapa e o gate de lá; o disco não muda.
        let vista = ver_etapa(&p.0, &id, Etapa::Planejar).unwrap();
        assert_eq!(vista.task.etapa, Etapa::Planejar);
        assert!(vista.gate.checagens.iter().any(|c| c.descricao.contains("plano") || c.descricao.contains("Plano")), "gate do Planejar");
        assert_eq!(p.task(&id).etapa, Etapa::Revisar);
        assert!(ver_etapa(&p.0, &id, Etapa::Qa).is_err(), "etapa futura não se vê");

        // Voltar direto para Especificar: uma linha só no histórico.
        let antes = p.task(&id).historico.len();
        let v = voltar_para(&p.0, &id, Etapa::Especificar).unwrap();
        assert_eq!(v.task.etapa, Etapa::Especificar);
        assert_eq!(v.task.historico.len(), antes + 1);
        assert!(v.task.historico.last().unwrap().texto.contains("Revisar para Especificar"));
        assert!(voltar_para(&p.0, &id, Etapa::Qa).is_err(), "não avança por aqui");
    }

    /// Reiniciar limpa a etapa e as seguintes, devolve o código se você pedir, e se desfaz.
    #[cfg(not(windows))]
    #[test]
    fn reiniciar_volta_a_etapa_e_o_codigo_e_da_para_desfazer() {
        let (p, id) = projeto_com_teste("reiniciar");
        let ler = |arquivo: &str| std::fs::read_to_string(p.0.join(arquivo)).ok();
        agente(&p, &id, Acao::Implementar, "echo 'certo, com a mudança' > soma.txt; echo novo > novo.txt", relato());
        let v = abrir_task(&p.0, &id).unwrap();
        assert!(v.mudancas.arquivos.len() == 2 && v.mudancas.arquivos.iter().all(|a| a.do_agente), "{:?}", v.mudancas);
        assert_eq!(mudados(&v), ["novo.txt", "soma.txt"]);
        assert_eq!(v.codigo_inicial.as_ref().map(|c| c.total), Some(2));
        avancar(&p.0, &id, "").unwrap();
        agente(&p, &id, Acao::Revisar, "", serde_json::json!({"nota": 9, "resumo": "", "achados": [], "perguntas": []}));
        avancar(&p.0, &id, "").unwrap();
        let script = serde_json::json!({"tipo": "sh", "conteudo": "grep certo soma.txt"});
        let antes = agente(&p, &id, Acao::Qa, "", serde_json::json!({"resultados": [{"id": "CA-01", "status": "passou", "como": "c", "evidencia": "e", "observacao": "", "script": script}], "perguntas": []}));
        definir_tags(&p.0, &id, &["frete".into()]).unwrap();
        let testes = armazem::pasta_task(&p.0, &id).unwrap().join("testes");
        assert!(testes.is_dir());

        // Só o QA: a revisão e o código ficam.
        assert!(reiniciar(&p.0, &id, Etapa::Concluida, false, false).is_err() && reiniciar(&p.0, &id, Etapa::Qa, true, false).is_err());
        let v = reiniciar(&p.0, &id, Etapa::Qa, false, false).unwrap();
        assert!(v.task.qa.is_empty() && v.task.revisoes.len() == 1 && v.task.implementacao.is_some() && !testes.exists());
        assert_eq!(v.reinicio.as_ref().map(|r| (r.etapa, r.codigo)), Some((Etapa::Qa, false)));
        // Trocar as tags não impede de desfazer, e elas ficam.
        definir_tags(&p.0, &id, &["outra".into()]).unwrap();
        let v = desfazer_reinicio(&p.0, &id).unwrap();
        assert!(v.gate.passou && testes.is_dir() && v.reinicio.is_none(), "{:?}", v.gate.checagens);
        assert_eq!((v.task.qa.len(), v.task.tags, v.task.execucoes.len()), (1, vec!["outra".to_string()], antes.task.execucoes.len()));

        // Desde Implementar, com o código: a sua mudança num arquivo dele vai e volta junto.
        std::fs::write(p.0.join("soma.txt"), "certo, e meu\n").unwrap();
        let v = reiniciar(&p.0, &id, Etapa::Implementar, true, false).unwrap();
        assert_eq!((ler("soma.txt").unwrap(), ler("novo.txt")), ("certo\n".to_string(), None));
        assert!(v.task.etapa == Etapa::Implementar && v.task.implementacao.is_none() && v.task.revisoes.is_empty() && v.mudancas.arquivos.is_empty());
        assert!(v.reinicio.as_ref().is_some_and(|r| r.codigo) && v.voltar_atras.is_none() && v.codigo_inicial.is_none());
        assert_eq!(v.task.execucoes.len(), antes.task.execucoes.len(), "o que já foi gasto continua contando");
        let v = desfazer_reinicio(&p.0, &id).unwrap();
        assert_eq!((ler("soma.txt").unwrap(), ler("novo.txt").unwrap(), v.task.etapa), ("certo, e meu\n".into(), "novo\n".into(), Etapa::Qa));
        assert_eq!(v.codigo_inicial.map(|c| c.total), Some(2));

        // A task inteira. Depois que ela anda, não se desfaz mais; o código ainda sim.
        let v = reiniciar(&p.0, &id, Etapa::Especificar, true, false).unwrap();
        assert!(v.task.etapa == Etapa::Especificar && v.spec_md.contains("CA-01") && v.reinicio.is_some());
        nova_pendencia(&p.0, &id, TipoPendencia::Externa, "x").unwrap();
        assert!(abrir_task(&p.0, &id).unwrap().reinicio.is_none() && desfazer_reinicio(&p.0, &id).is_err());
        // Spec do zero: volta o modelo em branco.
        let v = reiniciar(&p.0, &id, Etapa::Especificar, false, true).unwrap();
        assert!(!v.spec_md.contains("CA-01: Dado dois números") && v.spec_md.contains("## Critérios de aceite"), "{}", v.spec_md);
        assert!(desfazer_reinicio(&p.0, &id).unwrap().spec_md.contains("CA-01: Dado dois números"));
        assert!(reiniciar(&p.0, &id, Etapa::Qa, false, false).unwrap_err().to_string().contains("ainda não foi feita"));
    }

    #[cfg(not(windows))]
    #[test]
    fn piloto_segue_ate_precisar_de_voce() {
        let (p, id) = projeto_com_teste("piloto");
        // O mesmo agente falso serve a todos: cada um lê o que é seu da resposta.
        let tudo = serde_json::json!({
            "resumo": "Feito.", "arquivos_alterados": ["soma.txt"], "testes_rodados": "", "pendencias": [], "perguntas": [], "nota": 9, "achados": [],
            "resultados": [{"id": "CA-01", "status": "passou", "como": "c", "evidencia": "e", "observacao": "", "script": {"tipo": "sh", "conteudo": "grep certo soma.txt"}}]
        });
        roteiro(&p, "echo 'certo, novo' > soma.txt", tudo);
        let v = seguir_sozinho(&p.0, &p.0, &id, &Mudo).unwrap();
        assert_eq!(v.task.etapa, Etapa::Qa, "não conclui sozinho");
        assert_eq!(v.task.execucoes.iter().map(|e| e.acao.as_str()).collect::<Vec<_>>(), ["implementar", "revisar", "qa"]);
        assert!(v.gate.passou && v.task.historico.last().unwrap().texto.contains("Piloto automático parou: tudo passou"));

        // Os testes quebram: ele tenta corrigir uma vez e para.
        voltar_para(&p.0, &id, Etapa::Implementar).unwrap();
        std::fs::write(p.0.join("soma.txt"), "x\n").unwrap();
        roteiro(&p, "echo errado > soma.txt", relato());
        let v = seguir_sozinho(&p.0, &p.0, &id, &Mudo).unwrap();
        assert_eq!((v.task.etapa, v.task.execucoes.len()), (Etapa::Implementar, 4));
    }
}
