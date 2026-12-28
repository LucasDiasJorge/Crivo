use crate::fluxo::apoio::*;

/// Uma correção em Revisar ou no QA quebra os testes do projeto: o app roda os testes
/// sozinho, e a task não termina sem eles.
#[cfg(not(windows))]
#[test]
fn correcao_que_quebra_os_testes_trava_em_revisar_e_no_qa() {
    let (p, id) = projeto_com_teste("quebra");
    let passaram = |v: &VisaoTask| v.task.verificacao.as_ref().map(|x| x.ok);
    let valida = |v: &VisaoTask, descricao: &str| v.gate.checagens.iter().any(|c| c.descricao == descricao && c.ok);
    let revisao = |achados: serde_json::Value| serde_json::json!({"nota": 9, "resumo": "", "achados": achados, "perguntas": []});

    // Os testes rodam depois do Desenvolvedor: a etapa já sai liberada.
    let v = agente(&p, &id, Acao::Implementar, "echo 'certo, com a mudança' > soma.txt", relato());
    assert!(v.gate.passou && passaram(&v) == Some(true), "{:?}", v.gate.checagens);
    avancar(&p.0, &id, "").unwrap();

    // Revisar: a correção de um achado quebra os testes. (As datas têm segundos: `sleep`.)
    let achado = serde_json::json!([{"severidade": "importante", "arquivo": "soma.txt", "linha": 1, "problema": "p", "cenario": "c", "sugestao": "s", "regra": "", "tipo": "", "licao": ""}]);
    agente(&p, &id, Acao::Revisar, "", revisao(achado));
    decidir_achado(&p.0, &id, "R1-01", DecisaoAchado::Aceito, "", TipoPendencia::Externa).unwrap();
    let v = agente(&p, &id, Acao::CorrigirRevisao, "sleep 1.1; echo errado > soma.txt", relato());
    assert!(passaram(&v) == Some(false) && v.gate.falta_verificar && !valida(&v, "Revisão depois da última mudança"), "{:?}", v.gate.checagens);
    // Desfeita, o código volta a ser o que o Revisor viu; os testes é que rodaram no outro.
    let v = desfazer_execucao(&p.0, &id, false).unwrap();
    assert!(v.gate.falta_verificar && valida(&v, "Revisão depois da última mudança"), "{:?}", v.gate.checagens);
    desfazer_execucao(&p.0, &id, true).unwrap();
    // Uma revisão sem achados não esconde os testes quebrados.
    let v = agente(&p, &id, Acao::Revisar, "", revisao(serde_json::json!([])));
    assert!(v.gate.falta_verificar && avancar(&p.0, &id, "").is_err(), "{:?}", v.gate.checagens);
    // Corrigir os testes não obriga a voltar para Implementar.
    let v = agente(&p, &id, Acao::CorrigirVerificacao, "sleep 1.1; echo 'certo de novo' > soma.txt", relato());
    assert!(passaram(&v) == Some(true) && !v.gate.falta_verificar && !v.gate.passou, "{:?}", v.gate.checagens);
    assert!(agente(&p, &id, Acao::Revisar, "", revisao(serde_json::json!([]))).gate.passou);
    avancar(&p.0, &id, "").unwrap();

    // QA: o mesmo com a correção de um critério.
    let script = serde_json::json!({"tipo": "sh", "conteudo": "grep total soma.txt"});
    let v = agente(&p, &id, Acao::Qa, "", serde_json::json!({"resultados": [{"id": "CA-01", "status": "passou", "como": "c", "evidencia": "e", "observacao": "", "script": script}], "perguntas": []}));
    assert!(v.task.qa[0].resultados[0].status == StatusCriterio::Falhou && !v.gate.falta_verificar && !v.gate.qa_velho);
    let v = agente(&p, &id, Acao::CorrigirQa, "sleep 1.1; echo 'errado, com o total' > soma.txt", relato());
    assert!(v.gate.falta_verificar && v.gate.qa_velho, "{:?}", v.gate.checagens);
    let v = rodar_scripts_qa(&p.0, &id, "", &Mudo).unwrap();
    assert!(v.task.qa[1].resultados[0].status == StatusCriterio::Passou && !v.gate.qa_velho && avancar(&p.0, &id, "").is_err(), "{:?}", v.gate.checagens);
    let v = agente(&p, &id, Acao::CorrigirVerificacao, "echo 'certo, com o total' > soma.txt", relato());
    assert!(!v.gate.falta_verificar && v.gate.qa_velho, "{:?}", v.gate.checagens);
    assert!(rodar_scripts_qa(&p.0, &id, "", &Mudo).unwrap().gate.passou);
    assert_eq!(avancar(&p.0, &id, "").unwrap().task.etapa, Etapa::Concluida);
}

#[cfg(not(windows))]
#[test]
fn cada_acao_pode_ter_o_seu_modelo() {
    let (p, id) = projeto_com_teste("modelo-acao");
    mudar_config(&p, |c| {
        let dev = c.equipe.entry(Papel::Desenvolvedor).or_default();
        dev.modelo = "opus".into();
        dev.por_acao.insert("corrigir_verificacao".into(), ModeloDaAcao { modelo: "haiku".into(), esforco: String::new() });
    });
    let args = || std::fs::read_to_string(p.0.join(".memoria/args")).unwrap();
    let v = agente(&p, &id, Acao::Implementar, "echo \"$@\" > .memoria/args; echo errado > soma.txt", relato());
    assert!(args().contains("--model opus") && v.task.execucoes[0].modelo == "opus");
    let v = agente(&p, &id, Acao::CorrigirVerificacao, "echo \"$@\" > .memoria/args; echo certo > soma.txt", relato());
    assert!(args().contains("--model haiku") && v.task.execucoes[1].modelo == "haiku");
}

#[cfg(not(windows))]
#[test]
fn o_teto_para_antes_de_rodar_e_voce_libera() {
    let (p, id) = projeto_com_teste("teto");
    agente(&p, &id, Acao::Implementar, "", relato());
    let mut t = p.task(&id);
    t.execucoes[0].custo_usd = 2.0;
    armazem::gravar_task(&p.0, &t).unwrap();
    assert_eq!(abrir_task(&p.0, &id).unwrap().teto_usd, 0.0, "sem teto, por padrão");

    mudar_config(&p, |c| c.teto_usd = 1.5);
    let rodar = || executar(&p.0, &p.0, &id, Acao::Implementar, "", &Mudo);
    assert!(rodar().unwrap_err().to_string().contains("teto"));
    assert!(liberar_teto(&p.0, &id, 1.9).is_err(), "menos do que já gastou");
    assert_eq!(liberar_teto(&p.0, &id, 3.0).unwrap().teto_usd, 3.0);
    rodar().unwrap();
    mudar_config(&p, |c| c.teto_usd = 0.0);
    assert_eq!(abrir_task(&p.0, &id).unwrap().teto_usd, 0.0, "sem teto no projeto, o da task não vale");
    let mut c = armazem::ler_config(&p.0);
    c.teto_usd = -1.0;
    assert!(salvar_config(&p.0, c).is_err());
}

/// Uma queda de conexão é repetida, e o que já foi gasto entra na conta.
#[cfg(not(windows))]
#[test]
fn queda_de_rede_tenta_de_novo_sozinho() {
    let (p, id) = projeto_com_teste("rede");
    let queda = r#"{"type":"result","is_error":true,"result":"API Error: Connection error. (ECONNRESET)","total_cost_usd":0.5,"usage":{"input_tokens":10}}"#;
    let faz = format!("n=$(cat .memoria/n 2>/dev/null || echo 0); echo $((n+1)) > .memoria/n\nif [ $n -lt 1 ]; then echo 'certo, pela metade' > soma.txt; echo '{queda}'; exit 1; fi");
    let v = agente(&p, &id, Acao::Implementar, &faz, relato());
    assert_eq!(v.task.execucoes.len(), 1);
    assert!(v.task.execucoes[0].ok && v.task.execucoes[0].custo_usd == 0.5 && v.task.interrompida.is_none());

    // Sem novas tentativas, a queda aparece, e a próxima execução continua dali.
    mudar_config(&p, |c| c.tentativas = 0);
    std::fs::remove_file(p.0.join(".memoria/n")).unwrap();
    roteiro(&p, &faz, relato());
    assert!(executar(&p.0, &p.0, &id, Acao::Implementar, "", &Mudo).is_err());
    let i = p.task(&id).interrompida.unwrap();
    assert_eq!((i.acao.as_str(), i.arquivos), ("implementar", vec![]), "o arquivo já estava assim: nada a retomar nele");
}

/// O aviso do filtro vem no lugar da resposta, às vezes sem erro nenhum.
#[cfg(not(windows))]
#[test]
fn resposta_barrada_pelo_filtro_e_pedida_de_outro_jeito() {
    let (p, id) = projeto_com_teste("filtro");
    std::fs::write(p.0.join(".memoria/molde2.sh"), "#!/bin/sh\n(cat; for a in \"$@\"; do echo \"$a\"; [ -f \"$a\" ] && cat \"$a\"; done) > ./.memoria/entrada$(ls .memoria | grep -c ^entrada)\n. ./.memoria/roteiro.sh\n").unwrap();
    assert!(std::process::Command::new("install").args(["-m", "755", ".memoria/molde2.sh", ".memoria/claude"]).current_dir(&p.0).status().unwrap().success());
    p.mudar(&id, |t| t.etapa = Etapa::Especificar);
    let barrada = r#"{"type":"result","is_error":false,"result":"The model returned no content because the response was blocked by content filtering.","total_cost_usd":0,"usage":{}}"#;
    let faz = format!("if [ ! -f .memoria/n ]; then touch .memoria/n; echo '{barrada}'; exit 0; fi");
    let v = agente(&p, &id, Acao::Perguntar, &faz, serde_json::json!({"entendimento": "Somar dois números.", "perguntas": []}));
    assert_eq!(v.task.entendimento, "Somar dois números.");
    let pede_explicacao = |n: u32| {
        let pedido = std::fs::read_to_string(p.0.join(format!(".memoria/entrada{n}"))).unwrap();
        assert!(pedido.contains("entendimento") && pedido.contains("6. Dúvida de escopo"), "o trabalho é o mesmo");
        pedido.contains("explicacao") || pedido.contains("andamento, porque")
    };
    assert!(pede_explicacao(0) && !pede_explicacao(1));

    // Se continua barrada, o erro diz o que fazer.
    roteiro(&p, &format!("echo '{barrada}'; exit 0"), relato());
    let erro = executar(&p.0, &p.0, &id, Acao::Perguntar, "", &Mudo).unwrap_err().to_string();
    assert!(erro.contains("filtro de conteúdo") && erro.contains("Equipe") && !erro.contains("fora do formato"), "{erro}");
}

#[cfg(not(windows))]
#[test]
fn a_proxima_execucao_sabe_onde_a_outra_parou() {
    let (p, id) = projeto_com_teste("retomar");
    std::fs::write(p.0.join(".memoria/molde2.sh"), "#!/bin/sh\ncat > ./.memoria/entrada\n. ./.memoria/roteiro.sh\n").unwrap();
    assert!(std::process::Command::new("install").args(["-m", "755", ".memoria/molde2.sh", ".memoria/claude"]).current_dir(&p.0).status().unwrap().success());
    roteiro(&p, "echo 'certo, pela metade' > soma.txt; exit 1", relato());
    assert!(executar(&p.0, &p.0, &id, Acao::Implementar, "", &Gravador::parado()).is_err());
    let i = abrir_task(&p.0, &id).unwrap().task.interrompida.unwrap();
    assert_eq!((i.motivo.as_str(), i.arquivos.join(",").contains("soma.txt")), ("o dev parou", true), "{:?}", i.arquivos);

    let entrada = || std::fs::read_to_string(p.0.join(".memoria/entrada")).unwrap();
    let v = agente(&p, &id, Acao::Implementar, "", relato());
    assert!(entrada().contains("Execução anterior interrompida") && entrada().contains("soma.txt"));
    assert!(v.task.interrompida.is_none());
    agente(&p, &id, Acao::Implementar, "", relato());
    assert!(!entrada().contains("Execução anterior interrompida"));
}
