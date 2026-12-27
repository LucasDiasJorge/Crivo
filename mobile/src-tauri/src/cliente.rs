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
//!
//! E a versão deste app: PC e celular só conversam na mesma. Quem compara é o PC; aqui
//! basta recusar o que não diz a dele, que é de antes da 2.0.

use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Porta padrão do PC (a mesma de `remoto::PORTA`).
const PORTA: u16 = 7420;

/// O cabeçalho com a versão de cada lado (o mesmo de `atualizacao::CABECALHO`).
const VERSAO: &str = "Crivo-Versao";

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

    fn pedido(&self, metodo: &str, caminho: &str, segundos: u64) -> ureq::Request {
        ureq::request(metodo, &self.url(caminho))
            .set("Authorization", &format!("Bearer {}", self.codigo.trim()))
            .set(VERSAO, env!("CARGO_PKG_VERSION"))
            .timeout(Duration::from_secs(segundos))
    }

    pub fn get(&self, caminho: &str) -> Result<Value, String> {
        tratar(self.pedido("GET", caminho, 10).call())
    }

    pub fn post(&self, caminho: &str, corpo: &Value) -> Result<Value, String> {
        // Os comandos respondem rápido (as execuções de IA respondem "iniciado" e
        // seguem no PC), então um limite curto basta.
        self.post_com_limite(caminho, corpo, 30)
    }

    pub fn post_com_limite(&self, caminho: &str, corpo: &Value, segundos: u64) -> Result<Value, String> {
        tratar(self.pedido("POST", caminho, segundos).send_json(corpo))
    }
}

/// Resposta → JSON, ou uma mensagem que diz o que fazer.
fn tratar(resultado: Result<ureq::Response, ureq::Error>) -> Result<Value, String> {
    match resultado {
        Ok(resposta) | Err(ureq::Error::Status(_, resposta)) if resposta.header(VERSAO).is_none() => Err("O Crivo do PC é de uma versão antiga. Atualize o PC e o celular para a mesma versão.".into()),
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

    /// Um PC que responde sempre `cabecalhos` + `corpo`; devolve o endereço e o que ele recebeu.
    fn pc_de_mentira(cabecalhos: &str, corpo: &str) -> (Conexao, std::thread::JoinHandle<String>) {
        use std::io::{Read, Write};
        let porta = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let conexao = Conexao { endereco: porta.local_addr().unwrap().to_string(), codigo: "ABCD".into(), manter: false };
        let resposta = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n{cabecalhos}\r\n{corpo}", corpo.len());
        let recebido = std::thread::spawn(move || {
            let (mut canal, _) = porta.accept().unwrap();
            let mut pedido = [0; 2048];
            let n = canal.read(&mut pedido).unwrap();
            canal.write_all(resposta.as_bytes()).unwrap();
            String::from_utf8_lossy(&pedido[..n]).into_owned()
        });
        (conexao, recebido)
    }

    #[test]
    fn diz_a_versao_e_recusa_um_pc_antigo() {
        let (pc, recebido) = pc_de_mentira("Crivo-Versao: 2.0.0\r\n", "{\"ok\":true}");
        assert_eq!(pc.get("/api/ping").unwrap()["ok"], true);
        let pedido = recebido.join().unwrap();
        assert!(pedido.contains(&format!("Crivo-Versao: {}", env!("CARGO_PKG_VERSION"))) && pedido.contains("Authorization: Bearer ABCD"), "{pedido}");

        let (pc, _) = pc_de_mentira("", "{\"ok\":true}");
        assert!(pc.get("/api/ping").unwrap_err().contains("versão antiga"));
    }
}
