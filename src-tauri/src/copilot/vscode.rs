//! O Copilot pelo chat do VS Code: mandar o pedido e esperar o arquivo da resposta.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use serde::Serialize;

use super::*;
use crate::{armazem, modelo, workspace};

/// Quanto tempo esperar o chat do VS Code responder.
const ESPERA_MAXIMA_VSCODE: Duration = Duration::from_secs(2 * 60 * 60);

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

pub(super) fn espera() -> std::sync::MutexGuard<'static, Option<EsperaVsCode>> {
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

pub fn executar_vscode(p: Pedido, arquivo: &Path, andamento: &dyn Andamento) -> Resultado<Saida> {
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
    armazem::gravar(&arquivo_pedido, &prompt)?;
    *espera() = Some(EsperaVsCode {
        pasta: p.pasta.display().to_string(),
        arquivo_pedido: relativo(&arquivo_pedido),
        arquivo_resposta: relativo(arquivo),
        desde: modelo::agora(),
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
    andamento.conta("Pedido enviado ao chat do Copilot no VS Code. Acompanhe e aprove lá.".into());

    // Espera o arquivo da resposta. Se ele aparecer sem um JSON válido, avisa
    // (uma vez por versão do arquivo) em vez de esperar calado.
    let inicio = Instant::now();
    let mut ultimo_aviso = Instant::now();
    let mut versao_avisada: Option<SystemTime> = None;
    loop {
        if andamento.parou() {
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
                andamento.conta(aviso);
            }
        }
        if inicio.elapsed() > ESPERA_MAXIMA_VSCODE {
            return Err(regra!("O VS Code não gravou a resposta em 2 horas."));
        }
        if ultimo_aviso.elapsed() > Duration::from_secs(60) {
            andamento.conta(format!("Esperando o chat do VS Code… ({} min)", inicio.elapsed().as_secs() / 60));
            ultimo_aviso = Instant::now();
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}
