//! GitHub Copilot como ferramenta de um agente: a CLI e o chat do VS Code.
//!
//! O Copilot não tem resposta por JSON Schema nem relatório de custo. O app pede
//! a resposta no formato do schema e a lê de um jeito que cada um permite:
//!
//! - **CLI** (`copilot -p`): a última mensagem traz o JSON num bloco ```json;
//!   o app lê da saída do processo (`extrair_json`).
//! - **VS Code** (`code chat -m agent`): não há saída para ler, então o agente
//!   grava o JSON num arquivo combinado (`.memoria/tasks/<id>/.resposta-<ação>.json`)
//!   e o app espera o arquivo aparecer. Você acompanha e aprova no VS Code.
//!   Enquanto espera, o painel de progresso oferece: abrir o VS Code, mandar o
//!   pedido de novo ao chat, abrir ou copiar o pedido (salvo em
//!   `.pedido-<ação>.md`, ao lado) e colar a resposta à mão (`EsperaVsCode`).
//!
//! Os comandos de Git proibidos viram `--deny-tool=shell(git …)` na CLI.
//! Quem só lê também recebe `--deny-tool=write`.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use serde::Serialize;
use serde_json::Value;

use crate::claude::{Pedido, Saida};
use crate::erro::Resultado;
use crate::processo::{ler_linhas, ler_tudo, sem_janela};
use crate::regra;
use crate::workspace;

/// Quanto tempo esperar o chat do VS Code responder.
const ESPERA_MAXIMA_VSCODE: Duration = Duration::from_secs(2 * 60 * 60);

// ---------------------------------------------------------------------------
// Achar os executáveis
// ---------------------------------------------------------------------------

/// Um programa a rodar: o executável e os argumentos que vêm antes dos nossos
/// (ex.: `node caminho/do/copilot.js`).
pub struct Programa {
    pub executavel: PathBuf,
    pub prefixo: Vec<String>,
}

impl Programa {
    fn comando(&self) -> Command {
        let mut c = Command::new(&self.executavel);
        c.args(&self.prefixo);
        c
    }
}

/// Procura `nome.exe` e `nome.cmd` no PATH.
pub(crate) fn no_path(nome: &str) -> Option<PathBuf> {
    let caminhos = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&caminhos) {
        for ext in ["exe", "cmd", ""] {
            let candidato = if ext.is_empty() { dir.join(nome) } else { dir.join(format!("{nome}.{ext}")) };
            if candidato.is_file() {
                return Some(candidato);
            }
        }
    }
    None
}

/// Um `.cmd` do npm chama um script de `node_modules`. Rodar o script direto
/// (com o `node`) evita as regras de aspas do cmd.exe com textos longos.
fn script_do_atalho_npm(atalho: &Path) -> Option<PathBuf> {
    let texto = std::fs::read_to_string(atalho).ok()?;
    let inicio = texto.find("%dp0%\\node_modules\\")? + "%dp0%\\".len();
    let fim = texto[inicio..].find('"')? + inicio;
    // O atalho escreve o caminho com `\`, que só no Windows separa pastas: monta
    // parte por parte, para valer em qualquer sistema.
    let relativo: PathBuf = texto[inicio..fim].split(['\\', '/']).collect();
    let caminho = atalho.parent()?.join(relativo);
    caminho.is_file().then_some(caminho)
}

/// A CLI do Copilot (`copilot`). `configurado` = caminho escolhido pelo dev.
pub fn localizar_cli(configurado: &str) -> Resultado<Programa> {
    let caminho = if configurado.trim().is_empty() {
        no_path("copilot").ok_or_else(|| regra!("Não achei o GitHub Copilot CLI (`copilot`). Instale com `npm install -g @github/copilot` e faça o login (`copilot` e depois /login)."))?
    } else {
        PathBuf::from(configurado.trim())
    };
    if !caminho.exists() {
        return Err(regra!("O executável do Copilot configurado não existe: {}", caminho.display()));
    }
    let eh_cmd = caminho.extension().map(|e| e.eq_ignore_ascii_case("cmd")).unwrap_or(false);
    let eh_js = caminho.extension().map(|e| e == "js" || e == "mjs").unwrap_or(false);
    Ok(match (eh_cmd, eh_js) {
        (true, _) => match script_do_atalho_npm(&caminho) {
            Some(script) if script.extension().map(|e| e != "exe").unwrap_or(true) => Programa { executavel: "node".into(), prefixo: vec![script.display().to_string()] },
            Some(exe) => Programa { executavel: exe, prefixo: vec![] },
            None => Programa { executavel: caminho, prefixo: vec![] },
        },
        (_, true) => Programa { executavel: "node".into(), prefixo: vec![caminho.display().to_string()] },
        _ => Programa { executavel: caminho, prefixo: vec![] },
    })
}

/// O `code` do VS Code.
pub fn localizar_vscode() -> Resultado<Programa> {
    let caminho = no_path("code").ok_or_else(|| regra!("Não achei o VS Code (`code`) no PATH."))?;
    Ok(Programa { executavel: caminho, prefixo: vec![] })
}

// ---------------------------------------------------------------------------
// O prompt (as duas ferramentas recebem tudo numa mensagem só)
// ---------------------------------------------------------------------------

/// Sistema + mensagem + como entregar a resposta.
fn prompt_completo(p: &Pedido, entrega: &str) -> String {
    let schema = serde_json::from_str::<Value>(&p.schema).map(|v| serde_json::to_string_pretty(&v).unwrap_or_default()).unwrap_or_else(|_| p.schema.clone());
    format!(
        "{}\n\n---\n\n{}\n\n## Como entregar a resposta\n\n{entrega}\n\nO JSON segue exatamente este JSON Schema:\n\n```json\n{schema}\n```\n",
        p.sistema.trim(),
        p.mensagem.trim()
    )
}

/// Acha o JSON da resposta num texto: o do último bloco ```json, ou o último objeto
/// solto. Sempre o objeto **inteiro**, nunca um que está dentro de outro.
pub fn extrair_json(texto: &str) -> Option<Value> {
    ultimo_objeto(texto, "```json").or_else(|| ultimo_objeto(texto, "{"))
}

/// Tenta ler um objeto a partir de cada `marca`, da esquerda para a direita. O que está
/// dentro de um objeto já lido é pulado: pode haver `{` e até ```json nos textos dele.
fn ultimo_objeto(texto: &str, marca: &str) -> Option<Value> {
    let mut ultimo = None;
    let mut de = 0;
    while let Some(i) = texto[de..].find(marca) {
        let marca_em = de + i;
        let inicio = if marca == "{" { marca_em } else { marca_em + marca.len() };
        let mut leitor = serde_json::Deserializer::from_str(&texto[inicio..]).into_iter::<Value>();
        de = match leitor.next() {
            Some(Ok(v @ Value::Object(_))) => {
                ultimo = Some(v);
                inicio + leitor.byte_offset()
            }
            _ => marca_em + marca.len(),
        };
    }
    ultimo
}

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

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

/// O maior prompt que vai na linha de comando. O Windows aceita 32 mil caracteres
/// ao todo, e cada aspa conta dobrado; o resto fica para os outros argumentos.
const MAXIMO_NA_LINHA_DE_COMANDO: usize = 20_000;

/// Um prompt grande (ex.: a revisão com o diff) vai pela entrada padrão.
fn vai_pela_entrada(prompt: &str) -> bool {
    prompt.encode_utf16().count() + prompt.matches(['"', '\\']).count() > MAXIMO_NA_LINHA_DE_COMANDO
}

/// Os argumentos do `copilot`. Separado para poder testar.
pub fn argumentos_cli(p: &Pedido, prompt: &str) -> Vec<String> {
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

pub fn executar_cli(p: Pedido, ao_iniciar: impl FnOnce(u32), mut ao_progresso: impl FnMut(String)) -> Resultado<Saida> {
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
    ao_iniciar(filho.id());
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
                ao_progresso(t.chars().take(140).collect());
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

// ---------------------------------------------------------------------------
// VS Code
// ---------------------------------------------------------------------------

/// O pedido que está esperando o chat do VS Code (um por vez, como as execuções).
/// O painel de progresso lê isto (`espera_atual`) para mostrar os botões.
#[derive(Clone, Serialize)]
pub struct EsperaVsCode {
    pub pasta: String,
    /// Onde o pedido completo foi salvo (relativo ao projeto).
    pub arquivo_pedido: String,
    /// Onde o agente deve gravar a resposta (relativo ao projeto).
    pub arquivo_resposta: String,
    /// Desde quando espera (RFC 3339).
    pub desde: String,
    /// O último problema visto (ex.: a resposta chegou sem um JSON válido).
    pub aviso: String,
    /// O pedido inteiro (para "Copiar o pedido").
    pub prompt: String,
}

static ESPERA: Mutex<Option<EsperaVsCode>> = Mutex::new(None);

fn espera() -> std::sync::MutexGuard<'static, Option<EsperaVsCode>> {
    ESPERA.lock().unwrap_or_else(|e| e.into_inner())
}

/// O pedido esperando o VS Code agora, se houver.
pub fn espera_atual() -> Option<EsperaVsCode> {
    espera().clone()
}

/// O que o VS Code abre: a pasta do projeto ou o `.code-workspace` (com todos os projetos).
fn alvo_no_vscode(pasta: &Path) -> PathBuf {
    if workspace::eh_workspace(pasta) {
        workspace::arquivo_vscode(pasta)
    } else {
        pasta.to_path_buf()
    }
}

/// Abre um projeto ou um workspace no VS Code.
pub fn abrir_pasta_no_vscode(pasta: &Path) -> Resultado<()> {
    let mut c = localizar_vscode()?.comando();
    c.arg(alvo_no_vscode(pasta));
    sem_janela(&mut c).status().map_err(|e| regra!("Não consegui abrir o VS Code: {e}"))?;
    Ok(())
}

/// Abre (ou traz para a frente) a janela do VS Code com o projeto e manda o
/// pedido ao chat, em modo agente. O texto vai pela entrada padrão (o `-` no
/// fim): é longo e tem quebras de linha, não cabe na linha de comando.
fn mandar_ao_chat(pasta: &Path, prompt: &str) -> Resultado<()> {
    let code = localizar_vscode()?;
    let mut abrir = code.comando();
    abrir.arg(alvo_no_vscode(pasta));
    let _ = sem_janela(&mut abrir).status();
    std::thread::sleep(Duration::from_millis(1500));

    let mut chat = code.comando();
    chat.args(["chat", "-m", "agent", "-r", "Pedido do Crivo (detalhes abaixo)", "-"])
        .current_dir(pasta)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut filho = sem_janela(&mut chat).spawn().map_err(|e| regra!("Não consegui abrir o chat do VS Code: {e}"))?;
    if let Some(mut entrada) = filho.stdin.take() {
        entrada.write_all(prompt.as_bytes())?;
    }
    let _ = filho.wait();
    Ok(())
}

/// "Mandar de novo ao chat": o mesmo pedido, outra vez (fechou o chat, trocou de janela…).
pub fn reenviar() -> Resultado<()> {
    let e = espera_atual().ok_or_else(|| regra!("Nada esperando o VS Code agora."))?;
    mandar_ao_chat(Path::new(&e.pasta), &e.prompt)
}

/// Traz a janela do VS Code com o projeto; com `pedido`, abre também o arquivo do pedido.
pub fn abrir_no_vscode(pedido: bool) -> Resultado<()> {
    let e = espera_atual().ok_or_else(|| regra!("Nada esperando o VS Code agora."))?;
    let code = localizar_vscode()?;
    let mut c = code.comando();
    if pedido {
        c.args(["-r", &Path::new(&e.pasta).join(&e.arquivo_pedido).display().to_string()]);
    } else {
        c.arg(alvo_no_vscode(Path::new(&e.pasta)));
    }
    sem_janela(&mut c).status().map_err(|e| regra!("Não consegui abrir o VS Code: {e}"))?;
    Ok(())
}

/// "Colar a resposta": o texto que o Copilot deu no chat (com ou sem o bloco
/// ```json). Vira o arquivo da resposta, e a espera termina sozinha.
pub fn colar_resposta(texto: &str) -> Resultado<()> {
    let e = espera_atual().ok_or_else(|| regra!("Nada esperando o VS Code agora."))?;
    let valor = extrair_json(texto).ok_or_else(|| regra!("Não achei um JSON nesse texto. Cole a resposta inteira do Copilot (ou só o bloco ```json)."))?;
    let destino = Path::new(&e.pasta).join(&e.arquivo_resposta);
    std::fs::write(&destino, serde_json::to_string_pretty(&valor).unwrap_or_default())?;
    Ok(())
}

pub fn executar_vscode(p: Pedido, arquivo: &Path, deve_parar: impl Fn() -> bool, mut ao_progresso: impl FnMut(String)) -> Resultado<Saida> {
    localizar_vscode()?;
    let _ = std::fs::remove_file(arquivo); // uma resposta velha não pode valer
    let relativo = |caminho: &Path| caminho.strip_prefix(&p.pasta).unwrap_or(caminho).display().to_string().replace('\\', "/");
    // Com várias pastas abertas, um caminho relativo não diz em qual: vai o inteiro.
    let para_o_chat = |caminho: &Path| if workspace::eh_workspace(&p.pasta) { caminho.display().to_string() } else { relativo(caminho) };
    let prompt = prompt_completo(
        &p,
        &format!(
            "Ao terminar, grave a resposta JSON no arquivo `{}` (exceção ao artigo F5: é o único arquivo da .memoria que você pode criar). O Crivo está esperando esse arquivo. Não escreva mais nada nele.",
            para_o_chat(arquivo)
        ),
    );
    // O pedido também vai para um arquivo ao lado: dá para abrir no VS Code e
    // mandar de novo sem depender do texto que foi para o chat.
    let nome_pedido = arquivo.file_name().map(|n| n.to_string_lossy().replace(".resposta-", ".pedido-").replace(".json", ".md")).unwrap_or_else(|| ".pedido.md".into());
    let arquivo_pedido = arquivo.with_file_name(nome_pedido);
    crate::armazem::gravar(&arquivo_pedido, &prompt)?;
    *espera() = Some(EsperaVsCode {
        pasta: p.pasta.display().to_string(),
        arquivo_pedido: relativo(&arquivo_pedido),
        arquivo_resposta: relativo(arquivo),
        desde: crate::modelo::agora(),
        aviso: String::new(),
        prompt: prompt.clone(),
    });
    // Aconteça o que acontecer, a espera acaba com esta função.
    struct Limpar(PathBuf);
    impl Drop for Limpar {
        fn drop(&mut self) {
            *espera() = None;
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let _limpar = Limpar(arquivo_pedido);

    mandar_ao_chat(&p.pasta, &prompt)?;
    ao_progresso("Pedido enviado ao chat do Copilot no VS Code. Acompanhe e aprove lá.".into());

    // Espera o arquivo da resposta. Se ele aparecer sem um JSON válido, avisa
    // (uma vez por versão do arquivo) em vez de esperar calado.
    let inicio = Instant::now();
    let mut ultimo_aviso = Instant::now();
    let mut versao_avisada: Option<SystemTime> = None;
    loop {
        if deve_parar() {
            return Err(regra!("Espera pelo VS Code cancelada."));
        }
        if let Ok(texto) = std::fs::read_to_string(arquivo) {
            if let Some(valor) = extrair_json(&texto) {
                let _ = std::fs::remove_file(arquivo);
                return Ok(Saida { ok: true, estruturado: Some(valor), duracao_ms: inicio.elapsed().as_millis() as u64, ..Default::default() });
            }
            let versao = std::fs::metadata(arquivo).and_then(|m| m.modified()).ok();
            if versao != versao_avisada {
                versao_avisada = versao;
                let aviso = format!("A resposta chegou em {}, mas sem um JSON válido. Peça ao Copilot para corrigir, ou use \"Colar a resposta\".", relativo(arquivo));
                if let Some(e) = espera().as_mut() {
                    e.aviso = aviso.clone();
                }
                ao_progresso(aviso);
            }
        }
        if inicio.elapsed() > ESPERA_MAXIMA_VSCODE {
            return Err(regra!("O VS Code não gravou a resposta em 2 horas."));
        }
        if ultimo_aviso.elapsed() > Duration::from_secs(60) {
            ao_progresso(format!("Esperando o chat do VS Code… ({} min)", inicio.elapsed().as_secs() / 60));
            ultimo_aviso = Instant::now();
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

#[cfg(test)]
mod testes {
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
        let s = executar_cli(p, |_| {}, |_| {}).unwrap();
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
}
