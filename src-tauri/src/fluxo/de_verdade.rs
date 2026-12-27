//! Testes com a IA de verdade: gastam uso, e por isso só rodam quando você pede
//! (`cargo test -- --ignored`).

use super::apoio::*;

/// Teste de ponta a ponta com o Claude de verdade (gasta alguns centavos).
/// Não roda no `cargo test` normal; rode com:
/// `cargo test -- --ignored --nocapture especificador_de_verdade`
#[test]
#[ignore]
fn especificador_de_verdade() {
    let p = ProjetoTeste::novo("claude");
    let mut config = armazem::ler_config(&p.0);
    config.equipe.insert(Papel::Especificador, ConfigAgente { modelo: "haiku".into(), ..Default::default() });
    armazem::gravar_config(&p.0, &config).unwrap();
    let id = criar_task(&p.0, "Somar dois números").unwrap().task.id;
    salvar_spec(&p.0, &id, "# Somar dois números\n\n## Objetivo\nUma função soma(a, b) que devolve a soma.\n\n## Critérios de aceite\n- CA-01: soma rápida\n").unwrap();

    let v = executar(&p.0, &p.0, &id, Acao::Especificar, "", &Gravador::default()).expect("o Especificador deveria responder");
    println!("custo: US$ {:.4}, tokens: {}", v.custo_usd, v.tokens);
    match v.task.proposta {
        Some(Proposta::Spec { texto, mudancas }) => {
            println!("mudanças: {mudancas:#?}\n---\n{texto}");
            assert!(texto.contains("CA-01"));
        }
        outra => panic!("esperava proposta de spec, veio {outra:?}"),
    }
}

/// Ponta a ponta: o QA de verdade recebe o segredo no terminal, e o valor não
/// aparece em nada que o app grava ou mostra. Gasta centavos; rode com:
/// `cargo test -- --ignored --nocapture qa_mascara_segredo_de_verdade`
#[test]
#[ignore]
fn qa_mascara_segredo_de_verdade() {
    const SEGREDO: &str = "tk-9f8e7d6c5b4a";
    let p = ProjetoTeste::novo("segredo");
    let mut config = armazem::ler_config(&p.0);
    config.equipe.insert(Papel::Qa, ConfigAgente { modelo: "haiku".into(), ..Default::default() });
    armazem::gravar_config(&p.0, &config).unwrap();
    salvar_ambiente(&p.0, None, &format!("TFL_TOKEN={SEGREDO}\n")).unwrap();
    let id = criar_task(&p.0, "Token disponível").unwrap().task.id;
    salvar_spec(
        &p.0,
        &id,
        "# Token disponível\n\n## Objetivo\nO token de teste está disponível no ambiente.\n\n## Critérios de aceite\n- CA-01: Dado o ambiente de teste, quando se roda `printf %s \"$TFL_TOKEN\"`, então a saída começa com tk-\n",
    )
    .unwrap();
    p.mudar(&id, |t| t.etapa = Etapa::Qa);

    let andamento = Gravador::default();
    let v = executar(&p.0, &p.0, &id, Acao::Qa, "", &andamento).expect("o QA deveria responder");
    let estado = armazem::ler_ou_vazio(&armazem::pasta_task(&p.0, &id).unwrap().join("estado.json"));
    let linhas = andamento.linhas.borrow();
    println!("resultado: {:#?}", v.task.qa.last().map(|r| &r.resultados));
    println!("custo: US$ {:.4}", v.custo_usd);
    assert!(!estado.contains(SEGREDO), "o segredo vazou para o estado.json");
    assert!(!linhas.iter().any(|l| l.contains(SEGREDO)), "o segredo vazou no progresso");
    assert_eq!(v.task.qa.len(), 1);
}

/// O Roteirista escreve um insert de verdade, e o app simula e roda num SQLite.
/// `cargo test -- --ignored --nocapture roteirista_escreve_script_de_verdade`
#[test]
#[ignore]
fn roteirista_escreve_script_de_verdade() {
    let p = ProjetoTeste::novo("roteirista");
    std::fs::write(p.0.join("esquema.sql"), "CREATE TABLE tela_config (\n  id INTEGER PRIMARY KEY,\n  tela TEXT NOT NULL UNIQUE,\n  titulo TEXT NOT NULL,\n  itens_por_pagina INTEGER NOT NULL DEFAULT 20\n);\n").unwrap();
    std::fs::write(p.0.join("banco.py"), "import os, sqlite3\n\ndef conectar():\n    return sqlite3.connect(os.environ['DB_ARQUIVO'])\n").unwrap();
    let python = if cfg!(windows) { "py" } else { "python3" };
    let sql = |codigo: &str| {
        let s = std::process::Command::new(python).args(["-c", &format!("import sqlite3;c=sqlite3.connect('loja.db');{codigo}")]).env("PYTHONIOENCODING", "utf-8").current_dir(&p.0).output().unwrap();
        assert!(s.status.success(), "{}", String::from_utf8_lossy(&s.stderr));
        String::from_utf8_lossy(&s.stdout).trim().to_string()
    };
    sql("c.executescript(open('esquema.sql').read())");
    ambiente::gravar(&p.0, None, "DB_ARQUIVO=loja.db\n").unwrap();
    let mut config = armazem::ler_config(&p.0);
    config.equipe.insert(Papel::Roteirista, ConfigAgente { modelo: "haiku".into(), ..Default::default() });
    armazem::gravar_config(&p.0, &config).unwrap();
    let id = task_concluida(&p, "Tela de clientes").id;

    let pedido = "Script em Python que insere a configuração de uma tela em tela_config. Quero escolher a tela, o título e os itens por página.";
    let v = executar(&p.0, &p.0, &id, Acao::Scripts, pedido, &Gravador::default()).expect("o Roteirista deveria responder");
    let s = v.task.scripts[0].clone();
    println!("{s:#?}\n{}\ncusto: US$ {:.4}", std::fs::read_to_string(armazem::pasta_task(&p.0, &id).unwrap().join("scripts").join(&s.arquivo)).unwrap(), v.custo_usd);
    assert!(s.problema.is_empty() && s.simula && s.argumentos.len() == 3 && s.variaveis == ["DB_ARQUIVO"]);

    // Preenche pelo que o argumento parece ser: o nome é escolha do agente.
    let valores: BTreeMap<String, String> = s.argumentos.iter().map(|a| (a.nome.clone(), if a.tipo == TipoArgumento::Numero { "50" } else if a.nome.contains("tit") { "Relação d'água" } else { "clientes" }.to_string())).collect();
    let rodar = |simular| rodar_script(&p.0, &id, &s.nome, &valores, simular, &Mudo).unwrap().task.scripts[0].ultima.clone().unwrap();
    let contar = "print(c.execute('select tela, titulo, itens_por_pagina from tela_config').fetchall())";
    let u = rodar(true);
    println!("simulação: {}", u.saida);
    assert!(u.ok && u.saida.to_uppercase().contains("INSERT"));
    assert_eq!(sql(contar), "[]", "simular não insere");
    for _ in 0..2 {
        let u = rodar(false);
        println!("de verdade: {}", u.saida);
        assert!(u.ok);
        assert_eq!(sql(contar), "[('clientes', \"Relação d'água\", 50)]", "uma linha, mesmo rodando de novo");
    }
}

/// O Desenvolvedor muda o código de verdade, a execução é desfeita e refeita, e o
/// Revisor aponta um defeito plantado, com o tipo do erro.
/// `cargo test -- --ignored --nocapture desfaz_o_desenvolvedor_de_verdade`
#[test]
#[ignore]
fn desfaz_o_desenvolvedor_de_verdade() {
    let p = ProjetoTeste::novo("desfaz-real");
    let git = |args: &[&str]| assert!(std::process::Command::new("git").args(["-c", "user.name=T", "-c", "user.email=t@exemplo.com"]).args(args).current_dir(&p.0).status().unwrap().success());
    let original = "export function frete(total) {\n  return total > 100 ? 0 : 15;\n}\n";
    std::fs::write(p.0.join("package.json"), "{\"name\":\"loja\",\"type\":\"module\"}").unwrap();
    std::fs::write(p.0.join("frete.js"), original).unwrap();
    git(&["init", "-q", "-b", "main"]);
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "1"]);
    let mut config = armazem::ler_config(&p.0);
    for papel in [Papel::Desenvolvedor, Papel::Revisor] {
        config.equipe.insert(papel, ConfigAgente { modelo: "haiku".into(), ..Default::default() });
    }
    armazem::gravar_config(&p.0, &config).unwrap();
    let id = criar_task(&p.0, "Frete grátis").unwrap().task.id;
    definir_pequena(&p.0, &id, true).unwrap();
    salvar_spec(&p.0, &id, "# Frete grátis\n\n## Objetivo\nFrete grátis a partir de R$ 100, em frete.js. Crie também frete.test.js.\n\n## Critérios de aceite\n- CA-01: Dado um pedido de exatamente R$ 100, quando o frete é calculado, então ele é 0\n").unwrap();
    let na_etapa = |etapa| {
        let mut t = p.task(&id);
        t.etapa = etapa;
        armazem::gravar_task(&p.0, &t).unwrap();
    };
    let ler = |f: &str| std::fs::read_to_string(p.0.join(f)).unwrap_or_default().replace("\r\n", "\n");

    na_etapa(Etapa::Implementar);
    let v = executar(&p.0, &p.0, &id, Acao::Implementar, "", &Gravador::default()).expect("o Desenvolvedor deveria responder");
    let feito = ler("frete.js");
    println!("{:#?}\n{feito}\ncusto: US$ {:.4}", v.voltar_atras, v.custo_usd);
    assert!(feito != original && v.task.implementacao.is_some());
    assert!(v.voltar_atras.unwrap().arquivos.contains(&"frete.js".to_string()));

    let v = desfazer_execucao(&p.0, &id, false).unwrap();
    assert_eq!((ler("frete.js").as_str(), v.task.implementacao.is_none(), mudados(&v).len()), (original, true, 0));
    let v = desfazer_execucao(&p.0, &id, true).unwrap();
    assert!(ler("frete.js") == feito && v.task.implementacao.is_some());

    // Um defeito que ninguém deixaria passar.
    std::fs::write(p.0.join("frete.js"), format!("{feito}\nexport function buscar(db, nome) {{\n  return db.query(\"SELECT * FROM pedidos WHERE nome = '\" + nome + \"'\");\n}}\n")).unwrap();
    na_etapa(Etapa::Revisar);
    let v = executar(&p.0, &p.0, &id, Acao::Revisar, "", &Gravador::default()).expect("o Revisor deveria responder");
    let achados = &v.task.revisoes[0].achados;
    println!("{achados:#?}\ncusto: US$ {:.4}", v.custo_usd);
    assert!(!achados.is_empty() && achados.iter().all(|a| !a.tipo.is_empty()));
}

/// O QA escreve os scripts de verdade: um critério que vale e um com defeito.
/// `cargo test -- --ignored --nocapture qa_escreve_scripts_de_verdade`
#[test]
#[ignore]
fn qa_escreve_scripts_de_verdade() {
    let p = ProjetoTeste::novo("scripts-reais");
    std::fs::write(p.0.join("package.json"), "{\"name\":\"loja\",\"type\":\"module\"}").unwrap();
    // O defeito: `>` em vez de `>=`.
    std::fs::write(p.0.join("frete.js"), "export function frete(total) {\n  return total > 100 ? 0 : 15;\n}\n").unwrap();
    let mut config = armazem::ler_config(&p.0);
    config.equipe.insert(Papel::Qa, ConfigAgente { modelo: "haiku".into(), ..Default::default() });
    armazem::gravar_config(&p.0, &config).unwrap();
    let id = criar_task(&p.0, "Frete grátis").unwrap().task.id;
    salvar_spec(&p.0, &id, "# Frete grátis\n\n## Objetivo\nFrete grátis a partir de R$ 100.\n\n## Critérios de aceite\n- CA-01: Dado um pedido de R$ 99,99, quando o frete é calculado, então ele é 15\n- CA-02: Dado um pedido de exatamente R$ 100, quando o frete é calculado, então ele é 0\n").unwrap();
    p.mudar(&id, |t| t.etapa = Etapa::Qa);

    let v = executar(&p.0, &p.0, &id, Acao::Qa, "", &Gravador::default()).expect("o QA deveria responder");
    let r = &v.task.qa[0].resultados;
    println!("{r:#?}\ncusto: US$ {:.4}", v.custo_usd);
    for x in r {
        println!("--- {}\n{}", x.script, std::fs::read_to_string(armazem::pasta_task(&p.0, &id).unwrap().join("testes").join(&x.script)).unwrap_or_default());
    }
    assert!(r.iter().all(|x| !x.script.is_empty()), "todo critério com script");
    assert_eq!((r[0].status, r[1].status), (StatusCriterio::Passou, StatusCriterio::Falhou));

    // Corrige à mão: os mesmos scripts, sem IA, agora passam.
    std::fs::write(p.0.join("frete.js"), "export function frete(total) {\n  return total >= 100 ? 0 : 15;\n}\n").unwrap();
    let v = rodar_scripts_qa(&p.0, &id, "", &Mudo).unwrap();
    assert!(v.gate.passou, "{:?}", v.gate.checagens);
}

/// QA com o projeto no ar e o navegador (Playwright MCP), com o Claude real.
/// Na primeira vez, o npx baixa o @playwright/mcp.
/// `cargo test -- --ignored --nocapture qa_com_navegador_de_verdade`
#[test]
#[ignore]
fn qa_com_navegador_de_verdade() {
    testar_qa_com_navegador("navegador", ConfigAgente { modelo: "haiku".into(), ..Default::default() });
}

/// O mesmo, com o Copilot CLI instalado e logado (usa a sua assinatura).
/// `cargo test -- --ignored --nocapture qa_com_navegador_no_copilot`
#[test]
#[ignore]
fn qa_com_navegador_no_copilot() {
    testar_qa_com_navegador("navegador-copilot", ConfigAgente { ferramenta: Ferramenta::CopilotCli, modelo: String::new(), ..Default::default() });
}

fn testar_qa_com_navegador(nome: &str, agente: ConfigAgente) {
    let p = ProjetoTeste::novo(nome);
    std::fs::write(p.0.join("index.html"), "<!doctype html><html><head><title>Loja</title></head><body><h1>Loja Exemplo</h1><p>3 produtos</p></body></html>").unwrap();
    let porta = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut config = armazem::ler_config(&p.0);
    config.equipe.insert(Papel::Qa, agente);
    config.qa_rodando = QaRodando {
        comando: format!("python -m http.server {porta} --bind 127.0.0.1"),
        url: format!("http://127.0.0.1:{porta}/"),
        navegador: true,
        espera_segundos: 30,
        ..Default::default()
    };
    armazem::gravar_config(&p.0, &config).unwrap();
    let id = criar_task(&p.0, "Página inicial").unwrap().task.id;
    salvar_spec(&p.0, &id, "# Página inicial\n\n## Objetivo\nMostrar a loja.\n\n## Critérios de aceite\n- CA-01: Dado a página inicial, quando ela abre no navegador, então o título principal (h1) é \"Loja Exemplo\"\n").unwrap();
    p.mudar(&id, |t| t.etapa = Etapa::Qa);

    let andamento = Gravador::default();
    let v = executar(&p.0, &p.0, &id, Acao::Qa, "", &andamento).expect("o QA deveria responder");
    let linhas = andamento.linhas.borrow();
    println!("resultado: {:#?}", v.task.qa.last().map(|r| &r.resultados));
    println!("custo: US$ {:.4}", v.custo_usd);
    assert!(linhas.iter().any(|l| l.contains("Projeto no ar")));
    assert!(linhas.iter().any(|l| l.contains("playwright")), "o QA deveria ter usado o navegador");
    assert_eq!(v.task.qa.last().unwrap().resultados[0].status, StatusCriterio::Passou);
    // O projeto saiu do ar no fim.
    assert!(std::net::TcpStream::connect(("127.0.0.1", porta)).is_err(), "o servidor deveria ter sido derrubado");
}
