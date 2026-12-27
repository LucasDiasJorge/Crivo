use super::cli::*;
use super::programa::script_do_atalho_npm;
use super::vscode::espera;
use super::*;

fn pedido() -> Pedido {
    Pedido {
        pasta: ".".into(),
        executavel: String::new(),
        modelo: "gpt-6.2-sol".into(),
        esforco: String::new(),
        sistema: "S".into(),
        mensagem: "M".into(),
        ferramentas: vec![],
        negar: vec!["Bash(git commit:*)".into(), "Edit(.memoria/**)".into()],
        edita: false,
        schema: "{\"type\":\"object\"}".into(),
        ambiente: vec![],
        diretorios_extras: vec![],
        mcp: None,
        permitir_extra: vec![],
    }
}

#[test]
fn colar_a_resposta_grava_o_json_e_recusa_texto_sem_json() {
    let dir = std::env::temp_dir().join(format!("tfl-vscode-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    *espera() = Some(EsperaVsCode {
        pasta: dir.display().to_string(),
        arquivo_pedido: ".pedido-x.md".into(),
        arquivo_resposta: ".resposta-x.json".into(),
        desde: String::new(),
        aviso: String::new(),
        prompt: "P".into(),
    });
    assert!(colar_resposta("o Copilot respondeu só com texto").is_err());
    colar_resposta("Pronto!\n```json\n{\"nota\": 8}\n```").unwrap();
    let gravado: Value = serde_json::from_str(&std::fs::read_to_string(dir.join(".resposta-x.json")).unwrap()).unwrap();
    assert_eq!(gravado["nota"], 8);
    *espera() = None;
    assert!(colar_resposta("{}").is_err(), "sem espera, nada a colar");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn json_do_ultimo_bloco_ou_do_ultimo_objeto() {
    let t = "Pensando…\n```json\n{\"a\":1}\n```\nmais\n```json\n{\"a\":2}\n```\n";
    assert_eq!(extrair_json(t).unwrap()["a"], 2);
    assert_eq!(extrair_json("fim: {\"ok\": true} pronto").unwrap()["ok"], true);
    assert!(extrair_json("nada aqui").is_none());
}

/// Sem o bloco ```json, vinha só o último achado, e a nota se perdia.
#[test]
fn json_vem_inteiro_mesmo_com_objetos_dentro() {
    let v = serde_json::json!({ "nota": 6.5, "achados": [{ "arquivo": "a.rs" }, { "arquivo": "b.rs" }] });
    assert_eq!(extrair_json(&v.to_string()).unwrap(), v);
    assert_eq!(extrair_json(&format!("Pronto:\n{v:#}\n")).unwrap(), v);
}

#[test]
fn bloco_de_codigo_dentro_de_um_texto_do_json_nao_atrapalha() {
    let v = serde_json::json!({ "spec": "Exemplo:\n```json\n{ \"x\": 1 }\n```\nfim", "ok": true });
    assert_eq!(extrair_json(&format!("```json\n{v}\n```")).unwrap(), v);
    assert_eq!(extrair_json(&v.to_string()).unwrap(), v);
}

#[test]
fn argumentos_traduzem_proibicoes_e_quem_so_le() {
    let a = argumentos_cli(&pedido(), "P");
    assert_eq!(&a[..3], &["-p", "P", "--allow-all"]);
    assert!(a.contains(&"--deny-tool=shell(git commit)".to_string()));
    assert!(a.contains(&"--deny-tool=write".to_string()), "o Revisor/QA não escreve");
    assert!(!a.iter().any(|x| x.contains("Edit(")), "regra de arquivo do Claude não vai para o Copilot");
    assert!(a.windows(2).any(|w| w == ["--model", "gpt-6.2-sol"]));
}

#[test]
fn prompt_grande_vai_pela_entrada_padrao() {
    let grande = "x".repeat(MAXIMO_NA_LINHA_DE_COMANDO + 1);
    let a = argumentos_cli(&pedido(), &grande);
    assert_eq!(a[0], "--allow-all");
    assert!(!a.contains(&grande) && !a.contains(&"-p".to_string()));
    assert!(vai_pela_entrada(&"\"".repeat(MAXIMO_NA_LINHA_DE_COMANDO / 2 + 1)), "cada aspa conta dobrado");
    assert!(!vai_pela_entrada("curto"));
}

/// Um `copilot` de mentira (em Node) que diz quanto recebeu.
#[test]
fn prompt_grande_chega_inteiro_ao_processo() {
    let dir = std::env::temp_dir().join(format!("crivo-copilot-entrada-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let falso = dir.join("copilot.js");
    std::fs::write(&falso, "const t = require('fs').readFileSync(0, 'utf8');\nconsole.log('```json\\n' + JSON.stringify({ temFim: t.includes('FIM-DA-MENSAGEM'), grande: t.length > 200000 }) + '\\n```');\n").unwrap();
    let mensagem = format!("{}FIM-DA-MENSAGEM", "ação \"x\"\n".repeat(25_000));
    let p = Pedido { pasta: dir.clone(), executavel: falso.display().to_string(), mensagem, ..pedido() };
    let s = executar_cli(p, &crate::andamento::Mudo).unwrap();
    assert_eq!(s.estruturado.expect(&s.erro), serde_json::json!({ "temFim": true, "grande": true }));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn navegador_do_qa_chega_ao_copilot() {
    assert!(!argumentos_cli(&pedido(), "P").iter().any(|x| x.contains("mcp")), "sem navegador, nada de MCP");
    let com = Pedido { mcp: Some(r#"{"mcpServers":{"playwright":{"command":"npx","args":["-y"]}}}"#.into()), ..pedido() };
    let a = argumentos_cli(&com, "P");
    let i = a.iter().position(|x| x == "--additional-mcp-config").expect("o Copilot recebe o MCP");
    let v: Value = serde_json::from_str(&a[i + 1]).unwrap();
    let s = &v["mcpServers"]["playwright"];
    assert_eq!((s["type"].as_str(), s["command"].as_str(), s["tools"][0].as_str()), (Some("local"), Some("npx"), Some("*")));
}

#[test]
fn atalho_npm_aponta_para_o_script() {
    let dir = std::env::temp_dir().join(format!("tfl-shim-{}", std::process::id()));
    let script = dir.join("node_modules").join("@github").join("copilot").join("index.js");
    std::fs::create_dir_all(script.parent().unwrap()).unwrap();
    std::fs::write(&script, "").unwrap();
    let atalho = dir.join("copilot.cmd");
    std::fs::write(&atalho, "@ECHO off\r\n\"%_prog%\"  \"%dp0%\\node_modules\\@github\\copilot\\index.js\" %*\r\n").unwrap();
    assert_eq!(script_do_atalho_npm(&atalho).unwrap(), script);
    std::fs::remove_dir_all(&dir).unwrap();
}
