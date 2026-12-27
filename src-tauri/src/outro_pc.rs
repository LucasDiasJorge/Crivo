//! Controlar o Crivo de outro PC, como o celular faz.
//!
//! O outro PC (o que roda o Claude e tem os projetos) liga o acesso em
//! Celular › Ligar (remoto.rs). Este Crivo conecta com o endereço e o código
//! (ou o link do QR code) e passa a funcionar como controle remoto: a tela é a
//! mesma, mas os comandos vão pela rede (`chamar`) e o trabalho acontece lá.
//!
//! Por que o HTTP sai daqui (Rust) e não do JavaScript? A página do app roda em
//! `http://tauri.localhost`; um `fetch` dela para um IP da rede local esbarra nas
//! regras do navegador (CORS e acesso à rede privada). Pelo Rust, não.
//!
//! Este módulo espelha o `cliente.rs` do app do celular (mobile/src-tauri): são
//! crates separados, então o código é repetido de propósito, curto e igual.
//! O que nunca passa: variáveis de ambiente e o token do Jira (o servidor recusa).

use std::io::Read;
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::atualizacao::{self, CABECALHO};
use crate::comandos::Json;
use crate::diario::EstadoDiario;
use crate::erro::Resultado;
use crate::{armazem, regra, remoto};

const ARQUIVO: &str = "outro-pc.json";
/// De quanto em quanto tempo ler o diário de lá.
const ENTRE_LEITURAS: Duration = Duration::from_millis(1200);
const ESPERA_COMECAR: Duration = Duration::from_secs(20);

/// Onde está o outro PC e o código de pareamento.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Conexao {
    pub endereco: String,
    pub codigo: String,
}

/// O que a tela sabe da conexão (o código não volta para a tela).
#[derive(Serialize, Clone, Debug)]
pub struct SituacaoOutroPc {
    pub endereco: String,
}

impl Conexao {
    /// `192.168.0.12` → `http://192.168.0.12:7420/api/ping`.
    fn url(&self, caminho: &str) -> String {
        let e = self.endereco.trim().trim_start_matches("http://").trim_end_matches('/');
        let com_porta = if e.contains(':') { e.to_string() } else { format!("{e}:{}", remoto::PORTA) };
        format!("http://{com_porta}{caminho}")
    }

    fn pedir(&self, metodo: &str, caminho: &str, segundos: u64) -> ureq::Request {
        ureq::request(metodo, &self.url(caminho)).set("Authorization", &format!("Bearer {}", self.codigo.trim())).set(CABECALHO, atualizacao::ATUAL).timeout(Duration::from_secs(segundos))
    }

    fn get(&self, caminho: &str) -> Resultado<Json> {
        tratar(self.pedir("GET", caminho, 10).call())
    }

    fn post(&self, caminho: &str, corpo: &Value) -> Resultado<Json> {
        tratar(self.pedir("POST", caminho, 60).send_json(corpo))
    }

    /// O diário da execução que roda lá (as linhas a partir de `desde`).
    fn diario(&self, desde: usize) -> Resultado<EstadoDiario> {
        Ok(serde_json::from_str(&self.get(&format!("/api/progresso?desde={desde}"))?)?)
    }
}

/// Resposta → JSON, ou uma mensagem que diz o que fazer.
fn tratar(resultado: Result<ureq::Response, ureq::Error>) -> Resultado<Json> {
    let (codigo, resposta) = match resultado {
        Ok(resposta) => (200, resposta),
        Err(ureq::Error::Status(codigo, resposta)) => (codigo, resposta),
        Err(ureq::Error::Transport(t)) => {
            return Err(regra!(
                "Não alcancei o outro PC ({}). Confira: o Crivo está aberto lá, com Celular › Ligar, e as duas máquinas estão na mesma rede.",
                t.kind()
            ))
        }
    };
    let versao = resposta.header(CABECALHO).unwrap_or_default().to_string();
    let mut corpo = String::new();
    resposta.into_reader().read_to_string(&mut corpo).map_err(|e| regra!("Resposta inválida do outro PC: {e}"))?;
    if codigo == 200 {
        return atualizacao::conversa_com(&versao).map(|_| corpo);
    }
    // 4xx/5xx: o servidor manda {"erro": "..."} com a mensagem pronta.
    let corpo: Value = serde_json::from_str(&corpo).unwrap_or_default();
    Err(regra!("{}", corpo["erro"].as_str().map_or_else(|| format!("O outro PC respondeu com erro {codigo}."), str::to_string)))
}

/// Aceita o endereço digitado ou o link do QR code (`crivo://conectar?e=…&c=…`).
pub fn ler_convite(endereco: &str, codigo: &str) -> Conexao {
    let texto = endereco.trim();
    if let Some(consulta) = texto.strip_prefix("crivo://conectar?") {
        let mut e = String::new();
        let mut c = codigo.trim().to_string();
        for par in consulta.split('&') {
            match par.split_once('=') {
                Some(("e", v)) => e = v.to_string(),
                Some(("c", v)) => c = v.to_string(),
                _ => {}
            }
        }
        return Conexao { endereco: e, codigo: c };
    }
    Conexao { endereco: texto.to_string(), codigo: codigo.trim().to_string() }
}

/// A conexão ativa (`None` = este Crivo trabalha com os próprios projetos).
#[derive(Default)]
pub struct OutroPc(Mutex<Option<Conexao>>);

impl OutroPc {
    pub fn atual(&self) -> Option<Conexao> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// O que a tela pergunta ao abrir.
    pub fn situacao(&self) -> Option<SituacaoOutroPc> {
        self.atual().map(|c| SituacaoOutroPc { endereco: c.endereco })
    }

    fn definir(&self, conexao: Option<Conexao>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = conexao;
    }

    /// Na abertura do app: volta a conexão salva, se houver.
    pub fn carregar(&self, dir_app: &Path) {
        let salva = serde_json::from_str::<Conexao>(&armazem::ler_ou_vazio(&dir_app.join(ARQUIVO))).ok();
        self.definir(salva);
    }

    /// Confere com o outro PC (ping) e só então guarda.
    pub fn conectar(&self, dir_app: &Path, conexao: Conexao) -> Resultado<()> {
        if conexao.endereco.trim().is_empty() || conexao.codigo.trim().is_empty() {
            return Err(regra!("Preencha o endereço e o código (aparecem no outro PC, em Celular › Ligar)."));
        }
        conexao.get("/api/ping")?;
        armazem::gravar(&dir_app.join(ARQUIVO), &serde_json::to_string_pretty(&conexao)?)?;
        self.definir(Some(conexao));
        Ok(())
    }

    pub fn desconectar(&self, dir_app: &Path) {
        let _ = std::fs::remove_file(dir_app.join(ARQUIVO));
        self.definir(None);
    }

    fn conexao(&self) -> Resultado<Conexao> {
        self.atual().ok_or_else(|| regra!("Não há outro PC conectado."))
    }

    /// Um comando no outro PC (a mesma tabela do celular; remoto.rs).
    pub fn chamar(&self, comando: &str, args: &Value) -> Resultado<Json> {
        self.conexao()?.post(&format!("/api/{comando}"), args)
    }

    /// Uma execução longa lá: começa, conta cada linha aqui e devolve o que ela devolveu.
    pub fn seguir(&self, comando: &str, args: &Value, conta: impl Fn(&str)) -> Resultado<Json> {
        let conexao = self.conexao()?;
        let antes = conexao.diario(usize::MAX)?.geracao;
        self.chamar(comando, args)?;
        let inicio = Instant::now();
        let mut lidas = 0;
        loop {
            std::thread::sleep(ENTRE_LEITURAS);
            let diario = conexao.diario(lidas)?;
            if diario.geracao <= antes {
                if inicio.elapsed() > ESPERA_COMECAR {
                    return Err(regra!("O outro PC não começou a execução."));
                }
                continue;
            }
            diario.linhas.iter().for_each(|linha| conta(linha));
            lidas += diario.linhas.len();
            match (diario.executando, diario.erro.as_str()) {
                (Some(_), _) => {}
                (None, "") => return conexao.get("/api/resultado"),
                (None, erro) => return Err(regra!("{erro}")),
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn convite_do_qr_ou_endereco_digitado() {
        let c = ler_convite("crivo://conectar?e=192.168.0.12:7421&c=ABCD-EF12", "");
        assert_eq!(c, Conexao { endereco: "192.168.0.12:7421".into(), codigo: "ABCD-EF12".into() });
        let c = ler_convite(" 10.0.0.5 ", " K7QM-2XDP ");
        assert_eq!(c, Conexao { endereco: "10.0.0.5".into(), codigo: "K7QM-2XDP".into() });
        assert_eq!(c.url("/api/ping"), "http://10.0.0.5:7420/api/ping");
    }

    #[test]
    fn sem_conexao_ou_pc_desligado_dao_mensagens_claras() {
        let outro = OutroPc::default();
        assert!(outro.chamar("abrir_task", &Value::Null).unwrap_err().to_string().contains("Não há outro PC"));
        outro.definir(Some(Conexao { endereco: "127.0.0.1:9".into(), codigo: "X".into() }));
        assert!(outro.chamar("abrir_task", &Value::Null).unwrap_err().to_string().contains("Não alcancei"));
        assert!(outro.chamar("../x", &Value::Null).is_err(), "só nomes de comando");
    }

    /// Um PC que responde `respostas` em ordem, com a versão `versao`, e conta o que foi pedido.
    fn pc_de_mentira(versao: &'static str, respostas: Vec<String>) -> (OutroPc, std::thread::JoinHandle<Vec<String>>) {
        let servidor = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let outro = OutroPc::default();
        outro.definir(Some(Conexao { endereco: servidor.server_addr().to_string(), codigo: "ABCD".into() }));
        let pedidos = std::thread::spawn(move || {
            let responder = |corpo: String| {
                let pedido = servidor.recv().unwrap();
                let url = pedido.url().to_string();
                let cabecalho = tiny_http::Header::from_bytes(CABECALHO, versao).unwrap();
                pedido.respond(tiny_http::Response::from_string(corpo).with_header(cabecalho)).unwrap();
                url
            };
            respostas.into_iter().map(responder).collect()
        });
        (outro, pedidos)
    }

    #[test]
    fn outra_versao_nao_conversa() {
        let (outro, _) = pc_de_mentira("1.0.0", vec!["{}".into()]);
        let erro = outro.chamar("abrir_task", &Value::Null).unwrap_err().to_string();
        assert!(erro.contains("Atualize os dois lados"), "{erro}");
    }

    #[test]
    fn segue_uma_execucao_ate_o_fim_e_devolve_o_resultado() {
        let diario = |geracao: u32, executando: Option<&str>, linhas: &[&str]| {
            serde_json::json!({ "executando": executando, "task_id": "001", "linhas": linhas, "erro": "", "geracao": geracao }).to_string()
        };
        let (outro, pedidos) = pc_de_mentira(
            atualizacao::ATUAL,
            vec![diario(3, None, &[]), "{\"iniciado\":true}".into(), diario(4, Some("QA"), &["leu", "testou"]), diario(4, None, &["pronto"]), "{\"ok\":1}".into()],
        );
        let linhas = Mutex::new(Vec::new());
        let resultado = outro.seguir("executar", &Value::Null, |l| linhas.lock().unwrap().push(l.to_string())).unwrap();
        assert_eq!(resultado, "{\"ok\":1}");
        assert_eq!(linhas.into_inner().unwrap(), ["leu", "testou", "pronto"]);
        let pedidos = pedidos.join().unwrap();
        assert_eq!(pedidos[1..], ["/api/executar", "/api/progresso?desde=0", "/api/progresso?desde=2", "/api/resultado"]);
    }
}
