//! A conversa com o Crivo do PC, por HTTP no Wi-Fi.
//!
//! O PC (src-tauri/src/remoto.rs do app de mesa) responde em `http://<ip>:7420`:
//! - `GET  /api/ping`              confere se o endereço e o código estão certos;
//! - `POST /api/<comando>`         os mesmos comandos do app de mesa (lista fechada);
//! - `GET  /api/progresso?desde=N` acompanha uma execução de IA em andamento.
//!
//! Toda chamada leva, no cabeçalho `Authorization`, o código de pareamento ou,
//! com "Manter conectado", o token que o PC deu em troca dele
//! (`POST /api/manter_conectado`; veja src-tauri/src/aparelhos.rs no app de mesa).

use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Porta padrão do PC (a mesma de `remoto::PORTA`).
const PORTA: u16 = 7420;

/// Onde está o PC e com o que entrar. Guardado no celular (`conexao.json`) para
/// não pedir de novo a cada abertura. Os widgets (código Kotlin) leem o mesmo arquivo.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Conexao {
    pub endereco: String,
    /// O código de pareamento (vale até o PC gerar outro) ou, com `manter`, o
    /// token do aparelho (vale até você desconectar este celular no PC).
    pub codigo: String,
    /// "Manter conectado": `codigo` é um token. Arquivos antigos não têm o campo.
    #[serde(default)]
    pub manter: bool,
}

impl Conexao {
    /// `192.168.0.12` → `http://192.168.0.12:7420/api/ping`.
    fn url(&self, caminho: &str) -> String {
        let e = self.endereco.trim().trim_start_matches("http://").trim_end_matches('/');
        let com_porta = if e.contains(':') { e.to_string() } else { format!("{e}:{PORTA}") };
        format!("http://{com_porta}{caminho}")
    }

    fn autorizacao(&self) -> String {
        format!("Bearer {}", self.codigo.trim())
    }

    pub fn get(&self, caminho: &str) -> Result<Value, String> {
        tratar(ureq::get(&self.url(caminho)).set("Authorization", &self.autorizacao()).timeout(Duration::from_secs(10)).call())
    }

    pub fn post(&self, caminho: &str, corpo: &Value) -> Result<Value, String> {
        // Os comandos respondem rápido (as execuções de IA respondem "iniciado" e
        // seguem no PC), então um limite curto basta.
        self.post_com_limite(caminho, corpo, 30)
    }

    pub fn post_com_limite(&self, caminho: &str, corpo: &Value, segundos: u64) -> Result<Value, String> {
        tratar(ureq::post(&self.url(caminho)).set("Authorization", &self.autorizacao()).timeout(Duration::from_secs(segundos)).send_json(corpo))
    }
}

/// Resposta → JSON, ou uma mensagem que diz o que fazer.
fn tratar(resultado: Result<ureq::Response, ureq::Error>) -> Result<Value, String> {
    match resultado {
        Ok(resposta) => resposta.into_json::<Value>().map_err(|e| format!("Resposta inválida do PC: {e}")),
        // 4xx/5xx: o PC manda {"erro": "..."} com a mensagem em português.
        Err(ureq::Error::Status(codigo, resposta)) => {
            let corpo: Value = resposta.into_json().unwrap_or(Value::Null);
            Err(corpo["erro"].as_str().map(str::to_string).unwrap_or_else(|| format!("O PC respondeu com erro {codigo}.")))
        }
        Err(ureq::Error::Transport(t)) => Err(format!(
            "Não alcancei o PC ({}). Confira: o Crivo está aberto no PC, com Celular › Ligar, e os dois estão no mesmo Wi-Fi.",
            t.kind()
        )),
    }
}

pub fn carregar(dir: &Path) -> Option<Conexao> {
    let texto = std::fs::read_to_string(dir.join("conexao.json")).ok()?;
    serde_json::from_str(&texto).ok()
}

pub fn gravar(dir: &Path, conexao: &Conexao) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let texto = serde_json::to_string_pretty(conexao).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("conexao.json"), texto).map_err(|e| e.to_string())
}

pub fn esquecer(dir: &Path) {
    let _ = std::fs::remove_file(dir.join("conexao.json"));
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn url_poe_a_porta_padrao_quando_falta() {
        let c = Conexao { endereco: " 192.168.0.12 ".into(), codigo: "X".into(), manter: false };
        assert_eq!(c.url("/api/ping"), "http://192.168.0.12:7420/api/ping");
        let c = Conexao { endereco: "http://10.0.0.5:8000/".into(), codigo: "X".into(), manter: false };
        assert_eq!(c.url("/api/ping"), "http://10.0.0.5:8000/api/ping");
    }

    #[test]
    fn pc_desligado_vira_mensagem_que_ajuda() {
        // Porta 9 (discard) num endereço local sem ninguém ouvindo: falha de transporte.
        let c = Conexao { endereco: "127.0.0.1:9".into(), codigo: "X".into(), manter: false };
        let erro = c.get("/api/ping").unwrap_err();
        assert!(erro.contains("Não alcancei o PC"), "{erro}");
    }
}
