//! O projeto no ar para o QA: sobe o projeto com o comando configurado
//! (`npm run dev`, `cargo run`…), espera o endereço responder e, no fim,
//! derruba tudo (o comando e o que ele abriu).
//!
//! `ProjetoNoAr` derruba o projeto no `Drop`: mesmo se o QA falhar ou você
//! clicar em Parar, nada fica rodando para trás.
//!
//! O navegador é o Playwright MCP (`@playwright/mcp`, da Microsoft), passado
//! só na execução do QA, com perfil isolado (nunca o seu). Vale para o Claude
//! Code e o Copilot CLI. O chat do VS Code não recebe MCP de fora: lá, o QA usa
//! o navegador que o próprio chat tiver (`Navegador::DoVsCode`).

use std::collections::VecDeque;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::json;

use crate::erro::Resultado;
use crate::modelo::{Ferramenta, QaRodando};
use crate::processo::{ler_linhas, matar_arvore, sem_janela};
use crate::regra;

/// Quantas linhas da saída do projeto guardar (para explicar se ele cair).
const LINHAS_GUARDADAS: usize = 30;

/// Quanto esperar o resto da saída depois que o projeto termina. Tem limite
/// porque um processo que ele abriu pode continuar vivo e segurar a saída aberta.
const ESPERA_DO_FINAL_DA_SAIDA: Duration = Duration::from_secs(2);

pub struct ProjetoNoAr {
    filho: Child,
    pub comando: String,
    pub url: String,
}

impl Drop for ProjetoNoAr {
    fn drop(&mut self) {
        matar_arvore(self.filho.id());
        let _ = self.filho.wait();
    }
}

/// Sobe o projeto e espera ele responder. `ao_progresso` recebe o que está
/// acontecendo; `deve_parar` interrompe a espera (botão Parar).
pub fn subir(
    pasta: &Path,
    cfg: &QaRodando,
    ambiente: &[(String, String)],
    deve_parar: &dyn Fn() -> bool,
    ao_progresso: &mut dyn FnMut(String),
) -> Resultado<ProjetoNoAr> {
    let comando = cfg.comando.trim();
    ao_progresso(format!("Subindo o projeto: {comando}"));
    #[cfg(windows)]
    let mut cmd = {
        let mut c = Command::new("cmd");
        c.args(["/C", comando]);
        c
    };
    #[cfg(not(windows))]
    let mut cmd = {
        let mut c = Command::new("sh");
        c.args(["-c", comando]);
        c
    };
    cmd.current_dir(pasta).envs(ambiente.iter().cloned()).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut filho = sem_janela(&mut cmd).spawn().map_err(|e| regra!("Não consegui rodar `{comando}`: {e}"))?;

    // As últimas linhas da saída, para dizer por que o projeto caiu.
    let saida: Arc<Mutex<VecDeque<String>>> = Arc::default();
    // Ninguém manda nada por este canal: cada leitor segura uma ponta, e o canal
    // se desfaz quando todos terminam de ler.
    let (lendo, fim_da_leitura) = mpsc::channel::<()>();
    for leitor in [filho.stdout.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>), filho.stderr.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>)]
        .into_iter()
        .flatten()
    {
        let saida = Arc::clone(&saida);
        let lendo = lendo.clone();
        std::thread::spawn(move || {
            let _lendo = lendo;
            // Se a leitura falhar, ficam as linhas que já vieram.
            let _ = ler_linhas(leitor, |linha| {
                let mut s = saida.lock().unwrap_or_else(|e| e.into_inner());
                if s.len() == LINHAS_GUARDADAS {
                    s.pop_front();
                }
                s.push_back(linha);
            });
        });
    }
    drop(lendo);
    let no_ar = ProjetoNoAr { filho, comando: comando.to_string(), url: cfg.url.trim().to_string() };
    let final_da_saida = || saida.lock().map(|s| s.iter().cloned().collect::<Vec<_>>().join("\n")).unwrap_or_default();

    // Sem endereço: não há o que esperar; dá um tempo para o projeto subir.
    if no_ar.url.is_empty() {
        std::thread::sleep(Duration::from_secs(5));
        return Ok(no_ar);
    }
    let inicio = Instant::now();
    let limite = Duration::from_secs(cfg.espera_segundos.clamp(5, 600));
    let agente = ureq::AgentBuilder::new().timeout(Duration::from_secs(3)).build();
    let mut no_ar = no_ar;
    loop {
        if deve_parar() {
            return Err(regra!("Interrompido enquanto o projeto subia."));
        }
        if let Ok(Some(status)) = no_ar.filho.try_wait() {
            // O processo terminou, mas os leitores podem ainda não ter guardado as
            // últimas linhas, justo as que explicam a queda.
            let _ = fim_da_leitura.recv_timeout(ESPERA_DO_FINAL_DA_SAIDA);
            return Err(regra!("O projeto parou antes de responder (código {:?}). Final da saída:\n{}", status.code(), final_da_saida()));
        }
        // Qualquer resposta HTTP (até 404) quer dizer que o servidor está no ar.
        match agente.get(&no_ar.url).call() {
            Ok(_) | Err(ureq::Error::Status(..)) => {
                ao_progresso(format!("Projeto no ar em {} ({}s)", no_ar.url, inicio.elapsed().as_secs()));
                return Ok(no_ar);
            }
            Err(_) => {}
        }
        if inicio.elapsed() > limite {
            return Err(regra!("{} não respondeu em {}s. Final da saída:\n{}", no_ar.url, limite.as_secs(), final_da_saida()));
        }
        std::thread::sleep(Duration::from_millis(800));
    }
}

/// De onde vem o navegador do QA nesta execução.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Navegador {
    Nenhum,
    /// O Playwright MCP que o app passa, em perfil isolado.
    DoApp,
    /// O que o chat do VS Code tiver, se tiver: o app não tem como passar o dele.
    DoVsCode,
}

impl Navegador {
    pub fn escolher(cfg: &QaRodando, no_ar: bool, ferramenta: Ferramenta) -> Self {
        match ferramenta {
            _ if !no_ar || !cfg.navegador => Navegador::Nenhum,
            Ferramenta::ClaudeCode | Ferramenta::CopilotCli => Navegador::DoApp,
            Ferramenta::CopilotVscode => Navegador::DoVsCode,
        }
    }
}

/// O bloco do prompt do QA quando o app subiu o projeto.
pub fn bloco_para_prompt(no_ar: &ProjetoNoAr, navegador: Navegador) -> String {
    let mut m = format!("## O projeto está rodando\n\nO app subiu o projeto com `{}` (não suba outro nem o derrube).", no_ar.comando);
    if !no_ar.url.is_empty() {
        m.push_str(&format!(" Endereço: {}", no_ar.url));
    }
    m.push('\n');
    m.push_str(match navegador {
        Navegador::Nenhum => "",
        // Cada ferramenta põe um prefixo no nome (`mcp__playwright__`, `playwright-`).
        Navegador::DoApp => "Você tem um navegador (as ferramentas `browser_*` do servidor MCP `playwright`): use-o para os critérios de interface (abrir, clicar, preencher, ler a página). Tire print só quando ele for a prova de um critério, e sem `filename`: assim ele vai para a pasta de evidências, e não para o meio do projeto.\n",
        Navegador::DoVsCode => "Se este chat tiver ferramentas de navegador (as do VS Code ou as do Playwright MCP), use-as para os critérios de interface (abrir, clicar, preencher, ler a página), só neste endereço e sem contas pessoais. Se não tiver, o critério que só se prova no navegador fica `nao_testado`: diga isso em `observacao`.\n",
    });
    m.push('\n');
    m
}

/// A configuração do Playwright MCP, em JSON (`--mcp-config` no Claude Code; o
/// `copilot.rs` adapta para o `--additional-mcp-config`).
/// Perfil isolado: o navegador nunca usa o seu perfil, seus logins ou cookies.
pub fn mcp_navegador(cfg: &QaRodando, pasta_evidencias: &Path) -> String {
    let mut args = vec!["-y".to_string(), "@playwright/mcp@latest".into(), "--isolated".into(), "--output-dir".into(), pasta_evidencias.display().to_string()];
    if !cfg.navegador_visivel {
        args.push("--headless".into());
    }
    // No Windows, o `npx` é um .cmd: precisa do `cmd /c` para rodar.
    let (comando, args) = if cfg!(windows) {
        let mut a = vec!["/c".to_string(), "npx".into()];
        a.extend(args);
        ("cmd".to_string(), a)
    } else {
        ("npx".to_string(), args)
    };
    json!({ "mcpServers": { "playwright": { "command": comando, "args": args } } }).to_string()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn navegador_sempre_isolado_e_invisivel_por_padrao() {
        let cfg = QaRodando { navegador: true, ..Default::default() };
        let v: serde_json::Value = serde_json::from_str(&mcp_navegador(&cfg, Path::new("ev"))).unwrap();
        let args: Vec<String> = serde_json::from_value(v["mcpServers"]["playwright"]["args"].clone()).unwrap();
        assert!(args.contains(&"--isolated".to_string()), "nunca o perfil do usuário");
        assert!(args.contains(&"--headless".to_string()));
        let visivel = QaRodando { navegador: true, navegador_visivel: true, ..Default::default() };
        assert!(!mcp_navegador(&visivel, Path::new("ev")).contains("--headless"));
    }

    #[test]
    fn navegador_vale_para_o_claude_e_para_o_copilot() {
        let cfg = QaRodando { navegador: true, ..Default::default() };
        assert_eq!(Navegador::escolher(&cfg, true, Ferramenta::ClaudeCode), Navegador::DoApp);
        assert_eq!(Navegador::escolher(&cfg, true, Ferramenta::CopilotCli), Navegador::DoApp);
        assert_eq!(Navegador::escolher(&cfg, true, Ferramenta::CopilotVscode), Navegador::DoVsCode);
        assert_eq!(Navegador::escolher(&cfg, false, Ferramenta::CopilotCli), Navegador::Nenhum, "sem o projeto no ar, sem navegador");
        assert_eq!(Navegador::escolher(&QaRodando::default(), true, Ferramenta::CopilotCli), Navegador::Nenhum);
    }

    #[test]
    fn projeto_que_cai_explica_com_a_saida() {
        let dir = std::env::temp_dir();
        #[cfg(windows)]
        let comando = "echo porta ocupada & exit 3";
        #[cfg(not(windows))]
        let comando = "echo porta ocupada; exit 3";
        let cfg = QaRodando { comando: comando.into(), url: "http://127.0.0.1:9".into(), espera_segundos: 20, ..Default::default() };
        let erro = subir(&dir, &cfg, &[], &|| false, &mut |_| {}).err().expect("deveria falhar");
        let texto = erro.to_string();
        assert!(texto.contains("parou antes de responder"), "{texto}");
        assert!(texto.contains("porta ocupada"), "{texto}");
    }

    /// Só fora do Windows: o `&` que deixa um processo para trás é do `sh`.
    #[cfg(not(windows))]
    #[test]
    fn projeto_que_cai_nao_espera_quem_ficou_com_a_saida_aberta() {
        // O `sleep` herda a saída e a segura aberta depois que o projeto cai.
        let cfg = QaRodando { comando: "sleep 20 & echo porta ocupada; exit 3".into(), url: "http://127.0.0.1:9".into(), espera_segundos: 20, ..Default::default() };
        let inicio = Instant::now();
        let erro = subir(&std::env::temp_dir(), &cfg, &[], &|| false, &mut |_| {}).err().expect("deveria falhar");
        assert!(inicio.elapsed() < Duration::from_secs(15), "esperou o processo que ficou para trás: {:?}", inicio.elapsed());
        assert!(erro.to_string().contains("porta ocupada"), "{erro}");
    }

    /// O `printf` do `sh` escreve o byte solto (0xE3 é o "ã" do Latin-1). A leitura
    /// em si é testada em todos os sistemas em `processo.rs`.
    #[cfg(not(windows))]
    #[test]
    fn saida_que_nao_e_utf8_nao_esconde_o_resto() {
        let comando = r"printf 'n\343o achei\nporta ocupada\n'; exit 3";
        let cfg = QaRodando { comando: comando.into(), url: "http://127.0.0.1:9".into(), espera_segundos: 20, ..Default::default() };
        let erro = subir(&std::env::temp_dir(), &cfg, &[], &|| false, &mut |_| {}).err().expect("deveria falhar");
        let texto = erro.to_string();
        assert!(texto.contains("n\u{FFFD}o achei\nporta ocupada"), "{texto}");
    }

    #[test]
    fn espera_o_endereco_responder_e_derruba_no_fim() {
        // Um servidor HTTP mínimo em Rust, numa porta livre, no lugar do "projeto".
        let ouvinte = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let porta = ouvinte.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for conexao in ouvinte.incoming().flatten() {
                use std::io::{Read, Write};
                let mut c = conexao;
                // Lê o pedido antes de responder: fechar com dados não lidos faz o
                // Windows mandar RST, e o cliente veria "conexão resetada".
                let mut buf = [0u8; 1024];
                let mut lido = Vec::new();
                while let Ok(n) = c.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    lido.extend_from_slice(&buf[..n]);
                    if lido.windows(4).any(|j| j == b"\r\n\r\n") {
                        break;
                    }
                }
                let _ = c.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
            }
        });
        #[cfg(windows)]
        let comando = "ping -n 30 127.0.0.1 >NUL";
        #[cfg(not(windows))]
        let comando = "sleep 30";
        let cfg = QaRodando { comando: comando.into(), url: format!("http://127.0.0.1:{porta}"), espera_segundos: 20, ..Default::default() };
        let mut linhas = Vec::new();
        let no_ar = subir(&std::env::temp_dir(), &cfg, &[], &|| false, &mut |l| linhas.push(l)).expect("deveria subir");
        assert!(linhas.last().unwrap().contains("Projeto no ar"));
        let pid = no_ar.filho.id();
        drop(no_ar);
        // Depois do drop, o processo não existe mais.
        #[cfg(windows)]
        {
            let lista = Command::new("tasklist").args(["/FI", &format!("PID eq {pid}")]).output().unwrap();
            assert!(!String::from_utf8_lossy(&lista.stdout).contains(&pid.to_string()));
        }
    }
}
