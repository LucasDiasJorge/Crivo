//! Roda o Claude Code em modo não interativo (`claude -p`) e lê a resposta.
//!
//! Por que o CLI e não a API direto? O CLI já sabe ler arquivos, editar e rodar
//! comandos no projeto, respeita o `CLAUDE.md` e usa o login que você já tem.
//! O app só escolhe, por agente: o modelo, as ferramentas e o formato da
//! resposta. Não há teto de gasto (`--max-budget-usd`): o custo só é registrado.
//!
//! As opções que economizam tokens estão em `argumentos()` (cada uma comentada).
//!
//! A saída vem em `stream-json`: uma linha JSON por evento. Lemos linha a linha
//! para mostrar o progresso ao vivo, e a última (`"type": "result"`) traz a
//! resposta estruturada, o custo e os tokens.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::andamento::Andamento;
use crate::erro::Resultado;
use crate::ferramentas::{Pedido, Saida};
use crate::processo::{ler_linhas, ler_tudo, sem_janela};
use crate::regra;

/// A primeira versão do Claude Code que conhece todas as opções de `argumentos()`
/// (a última a chegar foi `--effort`). Usou uma opção mais nova? Suba aqui e no README.
const VERSAO_MINIMA: &str = "2.1.38";

/// Acha o executável do Claude Code.
///
/// No Windows, o `npm install -g` cria um `claude.cmd` que chama o `claude.exe`
/// de dentro de `node_modules`. Preferimos o `.exe` direto: passar argumentos
/// com aspas (o JSON Schema) por um `.cmd` é frágil.
pub fn localizar(configurado: &str) -> Resultado<PathBuf> {
    if !configurado.trim().is_empty() {
        let p = PathBuf::from(configurado.trim());
        return if p.exists() { Ok(p) } else { Err(regra!("O executável do Claude configurado não existe: {}", p.display())) };
    }
    let caminhos = std::env::var_os("PATH").unwrap_or_default();
    for dir in std::env::split_paths(&caminhos) {
        if cfg!(windows) {
            let exe = dir.join("claude.exe");
            if exe.is_file() {
                return Ok(exe);
            }
            if dir.join("claude.cmd").is_file() {
                let dentro = dir.join("node_modules").join("@anthropic-ai").join("claude-code").join("bin").join("claude.exe");
                if dentro.is_file() {
                    return Ok(dentro);
                }
                return Ok(dir.join("claude.cmd"));
            }
        } else if dir.join("claude").is_file() {
            return Ok(dir.join("claude"));
        }
    }
    Err(regra!("Não achei o Claude Code (`claude`) no PATH. Instale-o ou informe o caminho em Projeto › Configuração."))
}

/// Os argumentos do `claude`. Separado de `executar` para poder testar.
pub fn argumentos(p: &Pedido, arquivo_sistema: &Path) -> Vec<String> {
    let mut a: Vec<String> = vec![
        // Não interativo: lê o prompt da entrada padrão, responde e sai.
        "-p".into(),
        // Uma linha JSON por evento: progresso ao vivo + resultado final.
        "--output-format".into(),
        "stream-json".into(),
        "--verbose".into(), // exigido pelo stream-json no modo -p
        "--model".into(),
        p.modelo.clone(),
        // As regras e a skill entram no prompt de sistema, por arquivo (sem
        // problema de aspas e quebras de linha na linha de comando).
        "--append-system-prompt-file".into(),
        arquivo_sistema.display().to_string(),
        // Só as ferramentas do papel: menos definições no contexto = menos tokens.
        "--tools".into(),
        p.ferramentas.join(","),
        "--allowedTools".into(),
        p.ferramentas.iter().chain(&p.permitir_extra).cloned().collect::<Vec<_>>().join(","),
        // Sem servidores MCP do usuário: cada um custaria tokens de definição.
        // Só entra o que o app passar para esta execução (`mcp`).
        "--strict-mcp-config".into(),
        // Sem a lista de skills e comandos do usuário no contexto.
        "--disable-slash-commands".into(),
        // Execução descartável: nada de sessão salva para retomar.
        "--no-session-persistence".into(),
    ];
    if let Some(mcp) = &p.mcp {
        a.push("--mcp-config".into());
        a.push(mcp.clone());
    }
    if !p.negar.is_empty() {
        // Uma regra por argumento: um padrão de caminho pode ter vírgula ou espaço.
        a.push("--disallowedTools".into());
        a.extend(p.negar.iter().cloned());
    }
    // Quem edita aceita as edições sem perguntar (não há ninguém para responder).
    a.push("--permission-mode".into());
    a.push(if p.edita { "acceptEdits" } else { "default" }.into());
    if !p.schema.is_empty() {
        // A resposta final tem de seguir o schema: vem em `structured_output`.
        a.push("--json-schema".into());
        a.push(p.schema.clone());
    }
    if !p.esforco.trim().is_empty() {
        a.push("--effort".into());
        a.push(p.esforco.trim().into());
    }
    for dir in &p.diretorios_extras {
        a.push("--add-dir".into());
        a.push(dir.display().to_string());
    }
    a
}

/// Roda o Claude e espera terminar.
///
/// O andamento recebe uma frase curta por evento (ferramenta usada, texto).
pub fn executar(p: Pedido, andamento: &dyn Andamento) -> Resultado<Saida> {
    let exe = localizar(&p.executavel)?;
    let arquivo_sistema = arquivo_temporario("sistema")?;
    std::fs::write(&arquivo_sistema, &p.sistema)?;

    let mut cmd = Command::new(&exe);
    cmd.args(argumentos(&p, &arquivo_sistema))
        .current_dir(&p.pasta)
        .envs(p.ambiente.iter().map(|(k, v)| (k.as_str(), v.as_str())))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if !p.diretorios_extras.is_empty() {
        // Com outros projetos (`--add-dir`), o Claude Code também lê o CLAUDE.md de cada um.
        cmd.env("CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD", "1");
    }
    let mut filho = sem_janela(&mut cmd).spawn().map_err(|e| regra!("Não consegui iniciar o Claude ({}): {e}", exe.display()))?;
    andamento.iniciou(filho.id());

    // Manda o prompt pela entrada padrão e fecha (o `drop` fecha o pipe). Numa linha
    // à parte e sem `?`: se ele sair antes de ler tudo, a saída dele é que explica.
    if let Some(mut entrada) = filho.stdin.take() {
        let mensagem = p.mensagem;
        std::thread::spawn(move || {
            let _ = entrada.write_all(mensagem.as_bytes());
        });
    }

    // O stderr é lido em outra thread: se o buffer dele enchesse enquanto lemos o
    // stdout, os dois processos travariam esperando um pelo outro.
    let erro_padrao = filho.stderr.take();
    let leitor_erro = std::thread::spawn(move || erro_padrao.map(ler_tudo).unwrap_or_default());

    let mut saida: Option<Saida> = None;
    if let Some(stdout) = filho.stdout.take() {
        ler_linhas(stdout, |linha| {
            let Ok(evento) = serde_json::from_str::<Value>(&linha) else { return };
            if let Some(s) = ler_resultado(&evento) {
                saida = Some(s);
            } else {
                descrever_evento(&evento).into_iter().for_each(|l| andamento.conta(l));
            }
        })?;
    }

    let status = filho.wait()?;
    let stderr = leitor_erro.join().unwrap_or_default();
    let _ = std::fs::remove_file(&arquivo_sistema);

    if let Some(s) = saida {
        return Ok(s);
    }
    if let Some(opcao) = opcao_desconhecida(&stderr) {
        return Err(regra!(
            "A versão {} do Claude Code não conhece a opção {opcao}, que o Crivo usa. Rode `claude update` no terminal para ter a {VERSAO_MINIMA} ou mais nova. Se já atualizou, sobrou uma instalação antiga em {}: informe o caminho da nova em Ajustes do projeto › Equipe.",
            versao(&exe).unwrap_or_else(|| "?".into()),
            exe.display()
        ));
    }
    Err(regra!("O Claude terminou sem resultado (código {:?}). {}", status.code(), ultimas_linhas(&stderr, 8)))
}

/// A opção que o CLI recusou ("error: unknown option '--x'"): sinal de versão antiga.
fn opcao_desconhecida(stderr: &str) -> Option<&str> {
    stderr.split_once("error: unknown option '")?.1.split_once('\'').map(|(opcao, _)| opcao)
}

/// "2.0.30 (Claude Code)" → "2.0.30".
fn versao(exe: &Path) -> Option<String> {
    let saida = sem_janela(Command::new(exe).arg("--version").stdin(Stdio::null())).output().ok()?;
    String::from_utf8_lossy(&saida.stdout).split_whitespace().next().map(str::to_string)
}

/// Um caminho único na pasta temporária do sistema.
fn arquivo_temporario(nome: &str) -> Resultado<PathBuf> {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    Ok(std::env::temp_dir().join(format!("crivo-{nome}-{nanos}.md")))
}

fn ultimas_linhas(texto: &str, n: usize) -> String {
    let linhas: Vec<&str> = texto.lines().collect();
    linhas[linhas.len().saturating_sub(n)..].join("\n")
}

/// Lê o evento final (`"type": "result"`). `None` para qualquer outro evento.
pub fn ler_resultado(v: &Value) -> Option<Saida> {
    if v["type"] != "result" {
        return None;
    }
    let uso = &v["usage"];
    let n = |campo: &str| uso[campo].as_u64().unwrap_or(0);
    let erro = v["is_error"].as_bool().unwrap_or(false);
    let estruturado = v.get("structured_output").filter(|s| !s.is_null()).cloned();
    Some(Saida {
        ok: !erro && estruturado.is_some(),
        estruturado,
        texto: v["result"].as_str().unwrap_or_default().to_string(),
        custo_usd: v["total_cost_usd"].as_f64().unwrap_or(0.0),
        // Entrada conta também o que veio do cache (é contexto que o modelo leu).
        tokens_entrada: n("input_tokens") + n("cache_creation_input_tokens") + n("cache_read_input_tokens"),
        tokens_saida: n("output_tokens"),
        duracao_ms: v["duration_ms"].as_u64().unwrap_or(0),
        erro: if erro {
            v["result"].as_str().or(v["subtype"].as_str()).unwrap_or("erro desconhecido").to_string()
        } else {
            String::new()
        },
    })
}

/// O começo da linha em que o agente conta o que está pensando (regra 8 de
/// `_estudo.md`). As outras dizem o que ele fez ("Read src/main.rs").
pub const PENSAMENTO: &str = "💭 ";

/// As linhas do evento para o painel de progresso. Vazio se ele não interessa.
pub fn descrever_evento(v: &Value) -> Vec<String> {
    match v["type"].as_str().unwrap_or_default() {
        "system" if v["subtype"] == "init" => vec![format!("Sessão iniciada · {}", v["model"].as_str().unwrap_or("?"))],
        "assistant" => v["message"]["content"].as_array().into_iter().flatten().filter_map(descrever_parte).collect(),
        _ => Vec::new(),
    }
}

fn descrever_parte(parte: &Value) -> Option<String> {
    match parte["type"].as_str()? {
        "tool_use" => {
            let nome = parte["name"].as_str().unwrap_or("?");
            if nome == "StructuredOutput" {
                return Some("Entregando a resposta".into());
            }
            let e = &parte["input"];
            // O detalhe mais útil de cada ferramenta: o arquivo, o padrão ou o comando.
            let detalhe = ["file_path", "pattern", "command", "path"]
                .iter()
                .find_map(|k| e[*k].as_str())
                .unwrap_or("");
            Some(format!("{nome} {}", encurtar(detalhe, 90)).trim().to_string())
        }
        // O que ele escreve entre uma ferramenta e outra e, nos modelos que o mostram,
        // o raciocínio interno (nos outros, vem vazio).
        tipo @ ("text" | "thinking") => {
            let t = parte[tipo].as_str()?.trim();
            (!t.is_empty()).then(|| format!("{PENSAMENTO}{}", encurtar(t, 400)))
        }
        _ => None,
    }
}

/// Corta o texto em `max` caracteres (não bytes: acentos ocupam mais de um byte).
fn encurtar(texto: &str, max: usize) -> String {
    let uma_linha = texto.replace('\n', " ");
    if uma_linha.chars().count() <= max {
        uma_linha
    } else {
        format!("{}…", uma_linha.chars().take(max).collect::<String>())
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::andamento::Mudo;
    use serde_json::json;

    #[test]
    fn le_o_evento_final() {
        let v = json!({
            "type": "result", "is_error": false, "total_cost_usd": 0.0123, "duration_ms": 900,
            "result": "{\"ok\":true}", "structured_output": {"ok": true},
            "usage": {"input_tokens": 2, "cache_creation_input_tokens": 100, "cache_read_input_tokens": 50, "output_tokens": 30}
        });
        let s = ler_resultado(&v).unwrap();
        assert!(s.ok);
        assert_eq!(s.tokens_entrada, 152);
        assert_eq!(s.tokens_saida, 30);
        assert_eq!(s.estruturado.unwrap()["ok"], true);
    }

    #[test]
    fn resultado_sem_json_estruturado_nao_e_ok() {
        let v = json!({"type": "result", "is_error": false, "result": "texto solto", "usage": {}});
        assert!(!ler_resultado(&v).unwrap().ok);
    }

    #[test]
    fn descreve_ferramenta_com_o_arquivo() {
        let v = json!({"type": "assistant", "message": {"content": [
            {"type": "tool_use", "name": "Read", "input": {"file_path": "src/main.rs"}}
        ]}});
        assert_eq!(descrever_evento(&v), ["Read src/main.rs"]);
    }

    #[test]
    fn separa_o_que_ele_pensa_do_que_ele_faz() {
        let v = json!({"type": "assistant", "message": {"content": [
            {"type": "thinking", "thinking": "", "signature": "x"},
            {"type": "text", "text": "A data vem em UTC.\nVou seguir quem chama."},
            {"type": "tool_use", "name": "Grep", "input": {"pattern": "hoje"}}
        ]}});
        assert_eq!(descrever_evento(&v), ["💭 A data vem em UTC. Vou seguir quem chama.", "Grep hoje"]);
        assert!(descrever_evento(&json!({"type": "user"})).is_empty());
    }

    fn pedido() -> Pedido {
        Pedido {
            pasta: ".".into(),
            executavel: String::new(),
            modelo: "opus".into(),
            esforco: String::new(),
            sistema: String::new(),
            mensagem: String::new(),
            ferramentas: vec!["Read".into(), "Grep".into()],
            negar: vec![],
            edita: false,
            schema: "{}".into(),
            ambiente: vec![],
            mcp: None,
            permitir_extra: vec![],
            diretorios_extras: vec![],
        }
    }

    #[test]
    fn argumentos_de_quem_so_le_nao_aceitam_edicao() {
        let p = pedido();
        let a = argumentos(&p, Path::new("s.md"));
        let i = a.iter().position(|x| x == "--permission-mode").unwrap();
        assert_eq!(a[i + 1], "default");
        assert!(a.contains(&"Read,Grep".to_string()));
        assert!(!a.contains(&"--max-budget-usd".to_string()), "sem teto de gasto");
    }

    #[test]
    fn reconhece_a_opcao_que_o_cli_antigo_recusa() {
        assert_eq!(opcao_desconhecida("error: unknown option '--append-system-prompt-file'\n"), Some("--append-system-prompt-file"));
        assert_eq!(opcao_desconhecida("Invalid API key"), None);
    }

    /// Um `claude` de mentira que, como o antigo, sai sem ler o prompt.
    #[cfg(unix)]
    #[test]
    fn cli_antigo_diz_a_versao_e_como_atualizar() {
        use std::os::unix::fs::PermissionsExt;
        let pasta = std::env::temp_dir().join(format!("crivo-cli-antigo-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let exe = pasta.join("claude");
        let script = "#!/bin/sh\n[ \"$1\" = --version ] && echo '2.0.30 (Claude Code)' && exit\necho \"error: unknown option '--append-system-prompt-file'\" >&2\nexit 1\n";
        std::fs::write(&exe, script).unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();

        let mut p = pedido();
        p.executavel = exe.display().to_string();
        p.mensagem = "x".repeat(1_000_000); // maior que o pipe: a escrita falha no meio
        let erro = executar(p, &Mudo).unwrap_err().to_string();
        std::fs::remove_dir_all(&pasta).unwrap();

        assert!(erro.contains("--append-system-prompt-file"), "{erro}");
        assert!(erro.contains("2.0.30") && erro.contains(VERSAO_MINIMA) && erro.contains("claude update"), "{erro}");
    }

    #[test]
    fn encurta_sem_quebrar_acentos() {
        assert_eq!(encurtar("ação", 2), "aç…");
    }
}
