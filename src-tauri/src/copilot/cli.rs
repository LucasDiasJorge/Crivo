//! O Copilot pela linha de comando (`copilot -p`).

use std::io::Write;
use std::process::Stdio;
use std::time::Instant;

use super::*;
use crate::processo::{ler_linhas, ler_tudo};

/// "Bash(git commit:*)" → "shell(git commit)" (a sintaxe de permissão do Copilot CLI).
fn proibicao_para_copilot(regra_claude: &str) -> Option<String> {
    let dentro = regra_claude.strip_prefix("Bash(")?.strip_suffix(')')?;
    Some(format!("shell({})", dentro.trim_end_matches(":*").trim()))
}

/// O JSON de MCP do app no formato do Copilot, que pede o tipo do servidor e
/// quais ferramentas dele liberar.
fn mcp_para_copilot(mcp: &str) -> Option<String> {
    let mut v: Value = serde_json::from_str(mcp).ok()?;
    for servidor in v.get_mut("mcpServers")?.as_object_mut()?.values_mut() {
        servidor["type"] = "local".into();
        servidor["tools"] = serde_json::json!(["*"]);
    }
    Some(v.to_string())
}

/// O maior prompt que vai na linha de comando. O Windows aceita 32 mil caracteres
/// ao todo, e cada aspa conta dobrado; o resto fica para os outros argumentos.
pub(super) const MAXIMO_NA_LINHA_DE_COMANDO: usize = 20_000;

/// Um prompt grande (ex.: a revisão com o diff) vai pela entrada padrão.
pub(super) fn vai_pela_entrada(prompt: &str) -> bool {
    prompt.encode_utf16().count() + prompt.matches(['"', '\\']).count() > MAXIMO_NA_LINHA_DE_COMANDO
}

/// Os argumentos do `copilot`. Separado para poder testar.
pub(super) fn argumentos_cli(p: &Pedido, prompt: &str) -> Vec<String> {
    // Sem `-p`, o Copilot lê o pedido da entrada padrão e também termina sozinho.
    let mut a = if vai_pela_entrada(prompt) { Vec::new() } else { vec!["-p".to_string(), prompt.to_string()] };
    a.push("--allow-all".into());
    if !p.modelo.trim().is_empty() {
        a.push("--model".into());
        a.push(p.modelo.trim().into());
    }
    if !p.esforco.trim().is_empty() {
        a.push("--reasoning-effort".into());
        a.push(p.esforco.trim().into());
    }
    for regra in &p.negar {
        if let Some(r) = proibicao_para_copilot(regra) {
            a.push(format!("--deny-tool={r}"));
        }
    }
    if !p.edita {
        // Quem só lê não escreve arquivos.
        a.push("--deny-tool=write".into());
    }
    for dir in &p.diretorios_extras {
        a.push("--add-dir".into());
        a.push(dir.display().to_string());
    }
    // Só o que o app passar (o navegador do QA). O `--allow-all` já libera o uso.
    if let Some(mcp) = p.mcp.as_deref().and_then(mcp_para_copilot) {
        a.push("--additional-mcp-config".into());
        a.push(mcp);
    }
    a
}

pub fn executar_cli(p: Pedido, andamento: &dyn Andamento) -> Resultado<Saida> {
    let programa = localizar_cli(&p.executavel)?;
    let prompt = prompt_completo(
        &p,
        "Sua ÚLTIMA mensagem deve ser só o JSON da resposta, dentro de um bloco ```json … ```. Nada depois dele. Não grave a resposta em arquivo.",
    );
    let inicio = Instant::now();
    let mut cmd = programa.comando();
    cmd.args(argumentos_cli(&p, &prompt))
        .current_dir(&p.pasta)
        .envs(p.ambiente.iter().map(|(k, v)| (k.as_str(), v.as_str())))
        .stdin(if vai_pela_entrada(&prompt) { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut filho = sem_janela(&mut cmd).spawn().map_err(|e| regra!("Não consegui iniciar o Copilot CLI: {e}"))?;
    andamento.iniciou(filho.id());
    if let Some(mut entrada) = filho.stdin.take() {
        // Numa linha à parte: se ele escrever antes de ler tudo, ninguém trava.
        // Se fechar a entrada antes do fim, a saída dele é que explica.
        std::thread::spawn(move || {
            let _ = entrada.write_all(prompt.as_bytes());
        });
    }

    let erro_padrao = filho.stderr.take();
    let leitor_erro = std::thread::spawn(move || erro_padrao.map(ler_tudo).unwrap_or_default());
    let mut saida_completa = String::new();
    if let Some(stdout) = filho.stdout.take() {
        // Se a leitura falhar, fica o que já veio.
        let _ = ler_linhas(stdout, |linha| {
            let t = linha.trim();
            if !t.is_empty() && !t.starts_with('{') && !t.starts_with('"') && !t.starts_with('}') {
                andamento.conta(t.chars().take(140).collect());
            }
            saida_completa.push_str(&linha);
            saida_completa.push('\n');
        });
    }
    let status = filho.wait()?;
    let stderr = leitor_erro.join().unwrap_or_default();

    let estruturado = extrair_json(&saida_completa);
    let erro = if estruturado.is_some() {
        String::new()
    } else if !status.success() {
        format!("o Copilot saiu com código {:?}: {}", status.code(), stderr.lines().rev().take(5).collect::<Vec<_>>().join(" / "))
    } else {
        String::new()
    };
    Ok(Saida {
        ok: estruturado.is_some(),
        estruturado,
        texto: saida_completa.chars().rev().take(400).collect::<String>().chars().rev().collect(),
        duracao_ms: inicio.elapsed().as_millis() as u64,
        erro,
        ..Default::default()
    })
}
