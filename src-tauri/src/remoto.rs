//! Acesso pelo celular: um servidor HTTP pequeno, na rede Wi-Fi, que o app
//! Android (pasta `mobile/`) usa para controlar este Crivo.
//!
//! Desligado por padrão. Ao ligar (tela "Celular" do app de mesa):
//! - abre a porta 7420 na rede local (ou a próxima livre, até 7429, se outro
//!   programa ou outra cópia do Crivo já usa) e gera um **código de pareamento** novo;
//! - o celular manda o código em toda chamada (`Authorization: Bearer XXXX-XXXX`);
//! - ou, se marcou "Manter conectado", um token que sobrevive aos códigos novos
//!   (veja aparelhos.rs);
//! - 10 códigos (ou tokens) errados seguidos desligam o servidor (contra quem tenta adivinhar).
//!
//! O que se pode chamar daqui é a tabela de `comandos/`, menos os que são só do PC, e só
//! em projetos que você já abriu nele. **As variáveis de ambiente nunca saem por aqui**: a
//! conexão no Wi-Fi é HTTP, sem criptografia.
//!
//! As execuções de IA não seguram a conexão aberta por minutos: o comando responde na
//! hora, e quem pediu acompanha pelo `GET /api/progresso`, que lê o `Diario`.
//!
//! PC, celular e outro PC precisam ser da mesma versão (`atualizacao::conversa_com`): as
//! respostas mudam de formato de uma para a outra. Cada lado manda a sua em `CABECALHO`.

use std::io::{Read, Write};
use std::net::{IpAddr, UdpSocket};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};
use tiny_http::{Method, Request, Server};

use crate::atualizacao::{self, CABECALHO};
use crate::comandos::{self, Json};
use crate::diario::Diario;
use crate::erro::Resultado;
use crate::{anexos, aparelhos, regra};

pub const PORTA: u16 = 7420;
/// Quantas portas tentar a partir de `PORTA` (7420..=7429).
const PORTAS_A_TENTAR: u16 = 10;
const MAX_TENTATIVAS_ERRADAS: u32 = 10;
/// O maior pedido é um anexo da Constituição, em base64 (4 caracteres a cada 3 bytes).
const MAXIMO_DO_CORPO: usize = anexos::MAXIMO_DE_BYTES / 3 * 4 + 100_000;
/// Letras e números sem os que se confundem (0/O, 1/I/L).
const ALFABETO: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
/// Evento para a janela do PC quando algo muda pelo celular.
pub const EVENTO_REMOTO: &str = "remoto";

// ---------------------------------------------------------------------------
// O servidor
// ---------------------------------------------------------------------------

/// O que a tela "Celular" do PC mostra.
#[derive(Serialize, Clone, Default)]
pub struct SituacaoRemoto {
    pub ligado: bool,
    /// Ex.: `192.168.0.12:7420` (o que se digita no celular).
    pub endereco: String,
    pub codigo: String,
    /// Por que desligou sozinho, se foi o caso.
    pub aviso: String,
    /// O QR code com endereço e código (SVG em data URI, para um <img>).
    /// O app do celular lê e conecta sem digitar nada.
    pub qr: String,
}

/// O texto do QR code: `crivo://conectar?e=<endereço>&c=<código>`.
/// O celular entende esse formato em `mobile/src/qr.ts` (lerConviteQr).
pub fn convite(endereco: &str, codigo: &str) -> String {
    format!("crivo://conectar?e={endereco}&c={codigo}")
}

/// O QR code do convite, como SVG em data URI (base64).
fn qr_svg(texto: &str) -> String {
    use qrcode::render::svg;
    match qrcode::QrCode::new(texto.as_bytes()) {
        Ok(codigo) => {
            let desenho = codigo.render::<svg::Color>().min_dimensions(220, 220).quiet_zone(true).dark_color(svg::Color("#000000")).light_color(svg::Color("#ffffff")).build();
            format!("data:image/svg+xml;base64,{}", crate::integracoes::jira::base64(&desenho))
        }
        Err(_) => String::new(),
    }
}

struct Ligado {
    servidor: Arc<Server>,
    codigo: String,
    endereco: String,
}

/// Estado global (registrado em main.rs).
#[derive(Default)]
pub struct Remoto {
    ligado: Mutex<Option<Ligado>>,
    aviso: Mutex<String>,
    /// A porta da última vez: "Gerar outro código" volta para ela, senão o
    /// celular com "Manter conectado" ficaria com o endereço antigo.
    ultima_porta: Mutex<Option<u16>>,
}

impl Remoto {
    pub fn situacao(&self) -> SituacaoRemoto {
        let ligado = self.ligado.lock().unwrap_or_else(PoisonError::into_inner);
        let aviso = self.aviso.lock().unwrap_or_else(PoisonError::into_inner).clone();
        match ligado.as_ref() {
            Some(l) => SituacaoRemoto { ligado: true, endereco: l.endereco.clone(), codigo: l.codigo.clone(), aviso, qr: qr_svg(&convite(&l.endereco, &l.codigo)) },
            None => SituacaoRemoto { aviso, ..Default::default() },
        }
    }

    /// Abre o servidor com um código novo. Se já estava ligado, troca o código.
    pub fn ligar(&self, app: &AppHandle) -> Resultado<SituacaoRemoto> {
        self.desligar();
        let preferida = *self.ultima_porta.lock().unwrap_or_else(PoisonError::into_inner);
        let (servidor, porta) = abrir_servidor(preferida)?;
        *self.ultima_porta.lock().unwrap_or_else(PoisonError::into_inner) = Some(porta);
        let servidor = Arc::new(servidor);
        let codigo = gerar_codigo()?;
        let ip = ip_local().map(|ip| ip.to_string()).unwrap_or_else(|| "IP-deste-PC".into());
        // A porta vai no endereço (e no QR code): o celular segue a que abriu.
        let endereco = format!("{ip}:{porta}");
        *self.aviso.lock().unwrap_or_else(PoisonError::into_inner) = String::new();

        // A thread que aceita os pedidos. Termina quando `desligar` chama `unblock`.
        let (srv, cod, app2) = (servidor.clone(), codigo.clone(), app.clone());
        std::thread::spawn(move || {
            let erradas = Arc::new(AtomicU32::new(0));
            for pedido in srv.incoming_requests() {
                let (cod, app3, erradas, srv2) = (cod.clone(), app2.clone(), erradas.clone(), srv.clone());
                // Cada pedido na sua thread: um não espera o outro.
                std::thread::spawn(move || atender(pedido, &app3, &cod, &erradas, &srv2));
            }
        });

        *self.ligado.lock().unwrap_or_else(PoisonError::into_inner) = Some(Ligado { servidor, codigo, endereco });
        Ok(self.situacao())
    }

    pub fn desligar(&self) {
        if let Some(l) = self.ligado.lock().unwrap_or_else(PoisonError::into_inner).take() {
            l.servidor.unblock();
        }
    }

    fn desligar_com_aviso(&self, aviso: &str) {
        self.desligar();
        *self.aviso.lock().unwrap_or_else(PoisonError::into_inner) = aviso.to_string();
    }
}

/// Abre o servidor na primeira porta livre de 7420 a 7429. Devolve o servidor e a porta.
///
/// Com `preferida` (a porta de antes), insiste nela por até 1 segundo: ao gerar
/// outro código, o servidor antigo leva um instante para soltar a porta.
fn abrir_servidor(preferida: Option<u16>) -> Resultado<(Server, u16)> {
    if let Some(porta) = preferida {
        for _ in 0..20 {
            if let Ok(servidor) = Server::http(("0.0.0.0", porta)) {
                return Ok((servidor, porta));
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
    let mut ultimo_erro = String::new();
    for porta in PORTA..PORTA + PORTAS_A_TENTAR {
        match Server::http(("0.0.0.0", porta)) {
            Ok(servidor) => return Ok((servidor, porta)),
            Err(e) => ultimo_erro = e.to_string(),
        }
    }
    Err(regra!("Não consegui abrir nenhuma porta de {PORTA} a {}: {ultimo_erro}", PORTA + PORTAS_A_TENTAR - 1))
}

/// Código de 8 caracteres, como `K7QM-2XDP` (~40 bits de acaso).
fn gerar_codigo() -> Resultado<String> {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).map_err(|e| regra!("Sem números aleatórios do sistema: {e}"))?;
    let letras: String = bytes.iter().map(|b| ALFABETO[*b as usize % ALFABETO.len()] as char).collect();
    Ok(format!("{}-{}", &letras[..4], &letras[4..]))
}

/// O código como o celular mandou, sem hífen, espaço ou minúscula.
fn normalizar_codigo(texto: &str) -> String {
    texto.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_uppercase()).collect()
}

/// O IP deste PC na rede local. "Conectar" um socket UDP não manda nada pela
/// rede: só faz o sistema escolher a interface de saída, que é a do Wi-Fi/cabo.
fn ip_local() -> Option<IpAddr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.168.0.1:80").ok()?;
    socket.local_addr().ok().map(|a| a.ip())
}

// ---------------------------------------------------------------------------
// Um pedido
// ---------------------------------------------------------------------------

/// Responde JSON (com os cabeçalhos que deixam um navegador chamar, para testes).
///
/// Tudo numa escrita só: em duas, o sistema segura a segunda até o outro lado confirmar a
/// primeira, e cada resposta levaria uns 40 ms a mais.
fn responder(pedido: Request, status: &str, corpo: &str) {
    let resposta = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\n{CABECALHO}: {}\r\n\
         Access-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: Authorization, Content-Type, {CABECALHO}\r\n\
         Access-Control-Expose-Headers: {CABECALHO}\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\n\r\n{corpo}",
        corpo.len(),
        atualizacao::ATUAL,
    );
    let mut saida = pedido.into_writer();
    let _ = saida.write_all(resposta.as_bytes()).and_then(|_| saida.flush());
}

fn erro(mensagem: &str) -> Json {
    json!({ "erro": mensagem }).to_string()
}

fn cabecalho<'a>(pedido: &'a Request, nome: &'static str) -> &'a str {
    pedido.headers().iter().find(|h| h.field.equiv(nome)).map_or("", |h| h.value.as_str())
}

/// Com o que quem pediu entrou.
enum Entrou {
    /// O código de pareamento do momento.
    PeloCodigo,
    /// O token de um aparelho que ficou conectado (aparelhos.rs).
    PeloToken(String),
}

fn conferir(pedido: &Request, dir: &Path, codigo: &str) -> Result<Entrou, &'static str> {
    let enviado = cabecalho(pedido, "Authorization").trim_start_matches("Bearer").trim();
    if normalizar_codigo(enviado) == normalizar_codigo(codigo) {
        return Ok(Entrou::PeloCodigo);
    }
    if aparelhos::conferir(dir, enviado) {
        return Ok(Entrou::PeloToken(enviado.to_string()));
    }
    // Mensagens fixas, em português: o celular as reconhece para voltar à tela de conectar.
    Err(if enviado.starts_with(aparelhos::PREFIXO) { "Este aparelho foi desconectado no PC." } else { "Código de pareamento errado." })
}

fn atender(mut pedido: Request, app: &AppHandle, codigo: &str, erradas: &AtomicU32, servidor: &Server) {
    if *pedido.method() == Method::Options {
        return responder(pedido, "204 No Content", "");
    }
    let Ok(dir) = app.path().app_config_dir() else { return responder(pedido, "400 Bad Request", &erro("Sem pasta de dados do app.")) };
    let entrou = match conferir(&pedido, &dir, codigo) {
        Ok(entrou) => entrou,
        Err(motivo) => {
            if erradas.fetch_add(1, Ordering::SeqCst) + 1 >= MAX_TENTATIVAS_ERRADAS {
                app.state::<Remoto>().desligar_com_aviso("Desligado: 10 códigos errados seguidos. Ligue de novo para gerar outro código.");
                let _ = app.emit(EVENTO_REMOTO, json!({ "tipo": "desligado" }));
                servidor.unblock();
            }
            return responder(pedido, "401 Unauthorized", &erro(motivo));
        }
    };
    erradas.store(0, Ordering::SeqCst);
    let resposta = atualizacao::conversa_com(cabecalho(&pedido, CABECALHO)).and_then(|_| encaminhar(&mut pedido, app, &dir, entrou));
    match resposta {
        Ok(json) => responder(pedido, "200 OK", &json),
        Err(e) => responder(pedido, "400 Bad Request", &erro(&e.to_string())),
    }
}

/// O caminho do pedido: a conversa sobre a conexão, o diário ou um comando da tabela.
fn encaminhar(pedido: &mut Request, app: &AppHandle, dir: &Path, entrou: Entrou) -> Resultado<Json> {
    let url = pedido.url().to_string();
    let (caminho, consulta) = url.split_once('?').unwrap_or((&url, ""));
    let mut corpo = String::new();
    let _ = pedido.as_reader().take(MAXIMO_DO_CORPO as u64).read_to_string(&mut corpo);
    let args: Value = serde_json::from_str(&corpo).unwrap_or(Value::Null);
    let mudou_a_lista = || app.emit(EVENTO_REMOTO, json!({ "tipo": "aparelhos" }));

    match (pedido.method(), caminho.strip_prefix("/api/").unwrap_or("")) {
        (Method::Get, "ping") => Ok(json!({ "versao": atualizacao::ATUAL }).to_string()),
        (Method::Get, "progresso") => {
            let desde = consulta.strip_prefix("desde=").and_then(|n| n.parse().ok()).unwrap_or(0);
            Ok(serde_json::to_string(&app.state::<Diario>().ler(desde))?)
        }
        (Method::Get, "resultado") => Ok(app.state::<Diario>().resultado()),
        // "Manter conectado": troca o código do momento por um token que dura. Só com o
        // código (um token não cria outro).
        (Method::Post, "manter_conectado") => match entrou {
            Entrou::PeloToken(_) => Err(regra!("Para manter conectado, conecte com o código de pareamento.")),
            Entrou::PeloCodigo => {
                let token = aparelhos::novo(dir, args["nome"].as_str().unwrap_or_default())?;
                mudou_a_lista()?;
                Ok(json!({ "token": token }).to_string())
            }
        },
        // O celular pediu para ser esquecido ("Trocar de PC").
        (Method::Post, "esquecer_este_aparelho") => {
            if let Entrou::PeloToken(token) = entrou {
                aparelhos::esquecer_pelo_token(dir, &token)?;
                mudou_a_lista()?;
            }
            Ok("null".into())
        }
        (Method::Post, comando) if !comando.is_empty() => comandos::da_rede(app, comando, &args),
        _ => Err(regra!("Rota desconhecida: {caminho}")),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn convite_tem_endereco_e_codigo_e_vira_qr() {
        assert_eq!(convite("192.168.0.12:7420", "ABCD-EF12"), "crivo://conectar?e=192.168.0.12:7420&c=ABCD-EF12");
        let qr = qr_svg(&convite("192.168.0.12:7420", "ABCD-EF12"));
        assert!(qr.starts_with("data:image/svg+xml;base64,"));
    }

    #[test]
    fn gerar_outro_codigo_volta_para_a_mesma_porta() {
        // Uma porta livre qualquer (fora de 7420..7429, para não disputar com o teste abaixo).
        let livre = Server::http("0.0.0.0:0").unwrap().server_addr().to_ip().unwrap().port();
        let (antigo, porta) = abrir_servidor(Some(livre)).unwrap();
        assert_eq!(porta, livre);
        drop(antigo);
        let (_novo, porta_nova) = abrir_servidor(Some(livre)).unwrap();
        assert_eq!(porta_nova, livre, "o celular com Manter conectado guarda o endereço com a porta");
    }

    #[test]
    fn segunda_copia_abre_na_proxima_porta() {
        // Duas cópias do Crivo abertas (ex.: a instalada e a de desenvolvimento):
        // a segunda não falha, abre na porta seguinte.
        let (_a, porta_a) = abrir_servidor(None).unwrap();
        let (_b, porta_b) = abrir_servidor(None).unwrap();
        assert_ne!(porta_a, porta_b);
        assert!((PORTA..PORTA + PORTAS_A_TENTAR).contains(&porta_b));
    }

    #[test]
    fn codigo_tem_o_formato_e_nao_repete() {
        let a = gerar_codigo().unwrap();
        let b = gerar_codigo().unwrap();
        assert_eq!(a.len(), 9);
        assert_eq!(&a[4..5], "-");
        assert!(a.chars().filter(|c| *c != '-').all(|c| ALFABETO.contains(&(c as u8))));
        assert_ne!(a, b);
    }

    #[test]
    fn codigo_aceita_minuscula_e_sem_hifen() {
        assert_eq!(normalizar_codigo("k7qm 2xdp"), normalizar_codigo("K7QM-2XDP"));
    }
}
