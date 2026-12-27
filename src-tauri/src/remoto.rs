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
//! O que o celular pode chamar é uma lista fechada (`despachar`), e só em projetos
//! que você já abriu no PC (os recentes). **As variáveis de ambiente nunca saem
//! por aqui**: a conexão no Wi-Fi é HTTP, sem criptografia.
//!
//! As execuções de IA pelo celular não seguram a conexão aberta por minutos:
//! `executar` responde na hora e o celular acompanha pelo `GET /api/progresso`,
//! que lê o `Diario` (o mesmo que registra as execuções feitas no PC).

use std::io::Read;
use std::net::{IpAddr, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};
use tiny_http::{Header, Method, Request, Response, Server};

use crate::claude::PENSAMENTO;
use crate::erro::Resultado;
use crate::modelo::{AjusteCriterio, DecisaoAchado, ItemMemoria, RespostaPergunta, TipoPendencia};
use crate::painel::ResumoPainel;
use crate::processo::ProcessoAtual;
use crate::prompts::Acao;
use crate::{aparelhos, armazem, comandos, fluxo, projeto, regra, workspace};

pub const PORTA: u16 = 7420;
/// Quantas portas tentar a partir de `PORTA` (7420..=7429).
const PORTAS_A_TENTAR: u16 = 10;
const MAX_TENTATIVAS_ERRADAS: u32 = 10;
/// Letras e números sem os que se confundem (0/O, 1/I/L).
const ALFABETO: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
/// Evento para a janela do PC quando algo muda pelo celular.
pub const EVENTO_REMOTO: &str = "remoto";

// ---------------------------------------------------------------------------
// Diário das execuções (o celular acompanha por aqui)
// ---------------------------------------------------------------------------

/// O que está rodando (ou rodou por último) e as linhas de progresso.
#[derive(Serialize, Clone, Default)]
pub struct EstadoDiario {
    /// Título da execução em andamento; `None` quando nada roda.
    pub executando: Option<String>,
    pub task_id: String,
    /// Todas as linhas da execução atual (ou da última).
    pub linhas: Vec<String>,
    /// Os últimos pensamentos do agente, do mais novo para o mais antigo (já estão nas linhas).
    #[serde(skip)]
    pub pensamentos: Vec<String>,
    /// Erro da última execução, se falhou.
    pub erro: String,
    /// Conta as execuções: o celular sabe que começou outra.
    pub geracao: u64,
}

/// Quantos pensamentos ficam à mão para o widget.
const PENSAMENTOS: usize = 5;

#[derive(Default)]
pub struct Diario {
    interno: Mutex<EstadoDiario>,
}

impl Diario {
    fn trava(&self) -> std::sync::MutexGuard<'_, EstadoDiario> {
        self.interno.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn comecar(&self, titulo: &str, task_id: &str) {
        let mut d = self.trava();
        d.executando = Some(titulo.to_string());
        d.task_id = task_id.to_string();
        d.linhas.clear();
        d.pensamentos.clear();
        d.erro.clear();
        d.geracao += 1;
    }

    pub fn linha(&self, linha: &str) {
        let mut d = self.trava();
        if d.linhas.len() < 500 {
            d.linhas.push(linha.to_string());
        }
        if let Some(pensamento) = linha.strip_prefix(PENSAMENTO) {
            d.pensamentos.insert(0, pensamento.to_string());
            d.pensamentos.truncate(PENSAMENTOS);
        }
    }

    pub fn terminar(&self, erro: Option<String>) {
        let mut d = self.trava();
        d.executando = None;
        d.erro = erro.unwrap_or_default();
    }

    /// Só as linhas a partir de `desde` (o celular já tem as anteriores).
    pub fn ler(&self, desde: usize) -> EstadoDiario {
        let d = self.trava();
        EstadoDiario {
            executando: d.executando.clone(),
            task_id: d.task_id.clone(),
            linhas: d.linhas.iter().skip(desde).cloned().collect(),
            erro: d.erro.clone(),
            geracao: d.geracao,
            ..Default::default()
        }
    }

    /// Põe no resumo dos widgets o que está rodando agora.
    pub fn no_painel(&self, resumo: &mut ResumoPainel) {
        let d = self.trava();
        resumo.executando = d.executando.clone();
        resumo.ultima_linha = d.linhas.last().cloned().unwrap_or_default();
        resumo.pensamentos = d.pensamentos.clone();
    }
}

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
            format!("data:image/svg+xml;base64,{}", crate::integracoes::base64(&desenho))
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
        let ligado = self.ligado.lock().unwrap_or_else(|e| e.into_inner());
        let aviso = self.aviso.lock().unwrap_or_else(|e| e.into_inner()).clone();
        match ligado.as_ref() {
            Some(l) => SituacaoRemoto { ligado: true, endereco: l.endereco.clone(), codigo: l.codigo.clone(), aviso, qr: qr_svg(&convite(&l.endereco, &l.codigo)) },
            None => SituacaoRemoto { aviso, ..Default::default() },
        }
    }

    /// Abre o servidor com um código novo. Se já estava ligado, troca o código.
    pub fn ligar(&self, app: &AppHandle) -> Resultado<SituacaoRemoto> {
        self.desligar();
        let preferida = *self.ultima_porta.lock().unwrap_or_else(|e| e.into_inner());
        let (servidor, porta) = abrir_servidor(preferida)?;
        *self.ultima_porta.lock().unwrap_or_else(|e| e.into_inner()) = Some(porta);
        let servidor = Arc::new(servidor);
        let codigo = gerar_codigo()?;
        let ip = ip_local().map(|ip| ip.to_string()).unwrap_or_else(|| "IP-deste-PC".into());
        // A porta vai no endereço (e no QR code): o celular segue a que abriu.
        let endereco = format!("{ip}:{porta}");
        *self.aviso.lock().unwrap_or_else(|e| e.into_inner()) = String::new();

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

        *self.ligado.lock().unwrap_or_else(|e| e.into_inner()) = Some(Ligado { servidor, codigo, endereco });
        Ok(self.situacao())
    }

    pub fn desligar(&self) {
        if let Some(l) = self.ligado.lock().unwrap_or_else(|e| e.into_inner()).take() {
            l.servidor.unblock();
        }
    }

    fn desligar_com_aviso(&self, aviso: &str) {
        self.desligar();
        *self.aviso.lock().unwrap_or_else(|e| e.into_inner()) = aviso.to_string();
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

fn cabecalho(nome: &str, valor: &str) -> Header {
    Header::from_bytes(nome.as_bytes(), valor.as_bytes()).expect("cabeçalho ASCII válido")
}

/// Responde JSON (com os cabeçalhos que deixam um navegador chamar, para testes).
fn responder(pedido: Request, status: u16, corpo: &Value) {
    let resposta = Response::from_string(corpo.to_string())
        .with_status_code(status)
        .with_header(cabecalho("Content-Type", "application/json; charset=utf-8"))
        .with_header(cabecalho("Access-Control-Allow-Origin", "*"))
        .with_header(cabecalho("Access-Control-Allow-Headers", "Authorization, Content-Type"))
        .with_header(cabecalho("Access-Control-Allow-Methods", "GET, POST, OPTIONS"));
    let _ = pedido.respond(resposta);
}

fn atender(mut pedido: Request, app: &AppHandle, codigo: &str, erradas: &AtomicU32, servidor: &Server) {
    if *pedido.method() == Method::Options {
        return responder(pedido, 204, &Value::Null);
    }
    // Autenticação: o código no cabeçalho Authorization.
    let enviado = pedido
        .headers()
        .iter()
        .find(|h| h.field.equiv("Authorization"))
        .map(|h| h.value.as_str().trim_start_matches("Bearer").trim().to_string())
        .unwrap_or_default();
    // Vale o código do momento OU o token de um aparelho que ficou conectado.
    let dir = app.path().app_config_dir().ok();
    let pelo_codigo = normalizar_codigo(&enviado) == normalizar_codigo(codigo);
    let token = if pelo_codigo { None } else { Some(enviado.as_str()) };
    let pelo_token = token.is_some_and(|t| dir.as_deref().is_some_and(|d| aparelhos::conferir(d, t)));
    if !pelo_codigo && !pelo_token {
        let n = erradas.fetch_add(1, Ordering::SeqCst) + 1;
        if n >= MAX_TENTATIVAS_ERRADAS {
            app.state::<Remoto>().desligar_com_aviso("Desligado: 10 códigos errados seguidos. Ligue de novo para gerar outro código.");
            let _ = app.emit(EVENTO_REMOTO, json!({ "tipo": "desligado" }));
            servidor.unblock();
        }
        // Mensagens fixas, em português: o celular as reconhece para voltar à tela de conectar.
        let erro = if enviado.starts_with(aparelhos::PREFIXO) { "Este aparelho foi desconectado no PC." } else { "Código de pareamento errado." };
        return responder(pedido, 401, &json!({ "erro": erro }));
    }
    erradas.store(0, Ordering::SeqCst);

    let url = pedido.url().to_string();
    let (caminho, consulta) = url.split_once('?').unwrap_or((&url, ""));
    let resultado = match (pedido.method().clone(), caminho) {
        (Method::Get, "/api/ping") => Ok(json!({ "ok": true, "app": "Crivo", "versao": env!("CARGO_PKG_VERSION") })),
        // "Manter conectado": troca o código do momento por um token que dura.
        // Só com o código (um token não cria outro).
        (Method::Post, "/api/manter_conectado") => {
            if !pelo_codigo {
                Err(regra!("Para manter conectado, conecte com o código de pareamento."))
            } else if let Some(dir) = dir.as_deref() {
                let mut corpo = String::new();
                let _ = pedido.as_reader().take(10_000).read_to_string(&mut corpo);
                let nome = serde_json::from_str::<Value>(&corpo).ok().and_then(|v| v["nome"].as_str().map(str::to_string)).unwrap_or_default();
                let token = aparelhos::novo(dir, &nome);
                let _ = app.emit(EVENTO_REMOTO, json!({ "tipo": "aparelhos" }));
                token.map(|t| json!({ "token": t }))
            } else {
                Err(regra!("Sem pasta de dados do app."))
            }
        }
        // O celular pediu para ser esquecido ("Trocar de PC").
        (Method::Post, "/api/esquecer_este_aparelho") => match (token, dir.as_deref()) {
            (Some(t), Some(dir)) => {
                let r = aparelhos::esquecer_pelo_token(dir, t);
                let _ = app.emit(EVENTO_REMOTO, json!({ "tipo": "aparelhos" }));
                r.map(|_| json!({ "ok": true }))
            }
            _ => Ok(json!({ "ok": true })),
        },
        (Method::Get, "/api/progresso") => {
            let desde = consulta.strip_prefix("desde=").and_then(|n| n.parse().ok()).unwrap_or(0);
            serde_json::to_value(app.state::<Diario>().ler(desde)).map_err(Into::into)
        }
        (Method::Post, c) if c.starts_with("/api/") => {
            let mut corpo = String::new();
            // Um anexo vem inteiro no corpo, em base64 (4 caracteres a cada 3 bytes).
            let limite = if c == "/api/anexar_na_constituicao" { crate::anexos::MAXIMO_DE_BYTES / 3 * 4 + 100_000 } else { 2_000_000 };
            let _ = pedido.as_reader().take(limite as u64).read_to_string(&mut corpo);
            let args: Value = serde_json::from_str(&corpo).unwrap_or(Value::Null);
            despachar(app, &c["/api/".len()..], &args)
        }
        _ => Err(regra!("Rota desconhecida: {caminho}")),
    };
    match resultado {
        Ok(valor) => responder(pedido, 200, &valor),
        Err(e) => responder(pedido, 400, &json!({ "erro": e.to_string() })),
    }
}

/// Um argumento do corpo JSON, já no tipo certo.
fn arg<T: DeserializeOwned>(args: &Value, nome: &str) -> Resultado<T> {
    serde_json::from_value(args.get(nome).cloned().unwrap_or(Value::Null)).map_err(|_| regra!("Falta o argumento \"{nome}\"."))
}

/// A pasta do projeto, só se for um dos recentes (abertos no PC), um workspace ou
/// um projeto de um workspace (quem o pôs lá foi o dono do PC).
fn projeto_permitido(app: &AppHandle, args: &Value) -> Resultado<PathBuf> {
    let pasta: String = arg(args, "pasta")?;
    let dir = app.path().app_config_dir()?;
    let caminho = std::path::Path::new(&pasta);
    let permitido = armazem::ler_recentes(&dir).iter().any(|p| p == &pasta) || workspace::eh_workspace(caminho) || !workspace::do_projeto(caminho).is_empty();
    if !permitido {
        return Err(regra!("Abra este projeto no Crivo do PC primeiro."));
    }
    armazem::validar_projeto(&pasta)
}

/// Converte para JSON o que a função devolveu.
fn json_de<T: Serialize>(valor: Resultado<T>) -> Resultado<Value> {
    Ok(serde_json::to_value(valor?)?)
}

/// Avisa a janela do PC que uma task mudou pelo celular (ela relê, se estiver aberta).
fn avisar_mudanca(app: &AppHandle, task_id: &str) {
    let _ = app.emit(EVENTO_REMOTO, json!({ "tipo": "mudou", "task_id": task_id }));
}

/// A lista fechada do que o celular pode fazer. Ficam de fora, de propósito:
/// variáveis de ambiente (segredos em HTTP), configuração, skills e biblioteca.
fn despachar(app: &AppHandle, comando: &str, args: &Value) -> Resultado<Value> {
    // Tudo o que muda uma task avisa o PC no fim.
    let task_id: String = arg(args, "task_id").unwrap_or_default();
    let resposta = match comando {
        "projetos_recentes" => json_de(Ok(armazem::ler_recentes(&app.path().app_config_dir()?))),
        "listar_workspaces" => json_de(Ok(workspace::listar())),
        "indice_da_busca" => json_de(Ok(projeto::indice(&app.path().app_config_dir()?))),
        // Criar e mudar workspaces dá acesso a pastas novas: só no próprio PC.
        "criar_workspace" | "salvar_workspace" | "apagar_workspace" | "importar_workspace" => {
            Err(regra!("Workspaces se criam e se mudam no próprio PC. Daqui dá para abrir e trabalhar neles."))
        }
        "abrir_projeto" => json_de(Ok(projeto::abrir(&projeto_permitido(app, args)?))),
        "listar_equipe" => json_de(Ok(fluxo::listar_equipe(&projeto_permitido(app, args)?))),
        "ler_constituicao" => json_de(Ok(fluxo::ler_constituicao(&projeto_permitido(app, args)?))),
        "criar_task" => json_de(fluxo::criar_task(&projeto_permitido(app, args)?, &arg::<String>(args, "titulo")?)),
        "abrir_task" => json_de(fluxo::abrir_task(&projeto_permitido(app, args)?, &task_id)),
        "apagar_task" => {
            comandos::apagar_task_reservando(app, &projeto_permitido(app, args)?, &task_id)?;
            // Se ela estiver aberta aqui, a janela sai dela.
            let _ = app.emit(EVENTO_REMOTO, json!({ "tipo": "apagada", "task_id": task_id }));
            json_de(Ok(()))
        }
        "apagar_script" => json_de(fluxo::apagar_script(&projeto_permitido(app, args)?, &task_id, &arg::<String>(args, "nome")?)),
        "salvar_spec" => json_de(fluxo::salvar_spec(&projeto_permitido(app, args)?, &task_id, &arg::<String>(args, "texto")?)),
        "aprovar_plano" => json_de(fluxo::aprovar_plano(&projeto_permitido(app, args)?, &task_id, arg(args, "aprovado")?)),
        "avancar" => json_de(fluxo::avancar(&projeto_permitido(app, args)?, &task_id, &arg::<String>(args, "justificativa").unwrap_or_default())),
        "voltar" => json_de(fluxo::voltar(&projeto_permitido(app, args)?, &task_id)),
        "voltar_para" => json_de(fluxo::voltar_para(&projeto_permitido(app, args)?, &task_id, arg::<crate::modelo::Etapa>(args, "etapa")?)),
        "ver_etapa" => json_de(fluxo::ver_etapa(&projeto_permitido(app, args)?, &task_id, arg::<crate::modelo::Etapa>(args, "etapa")?)),
        "aplicar_proposta" => json_de(fluxo::aplicar_proposta(&projeto_permitido(app, args)?, &task_id)),
        "descartar_proposta" => json_de(fluxo::descartar_proposta(&projeto_permitido(app, args)?, &task_id)),
        "decidir_achado" => json_de(fluxo::decidir_achado(
            &projeto_permitido(app, args)?,
            &task_id,
            &arg::<String>(args, "achado_id")?,
            arg::<DecisaoAchado>(args, "decisao")?,
            &arg::<String>(args, "motivo").unwrap_or_default(),
            arg::<TipoPendencia>(args, "tipo").unwrap_or_default(),
        )),
        "orientar" => json_de(fluxo::orientar(&projeto_permitido(app, args)?, &task_id, &arg::<String>(args, "item_id")?, &arg::<String>(args, "texto").unwrap_or_default())),
        "ajustar_criterio" => json_de(fluxo::ajustar_criterio(
            &projeto_permitido(app, args)?,
            &task_id,
            &arg::<String>(args, "criterio_id")?,
            arg::<AjusteCriterio>(args, "ajuste")?,
            &arg::<String>(args, "texto").unwrap_or_default(),
            arg::<TipoPendencia>(args, "tipo").unwrap_or_default(),
        )),
        "adiar_checagem" => json_de(fluxo::adiar_checagem(
            &projeto_permitido(app, args)?,
            &task_id,
            &arg::<String>(args, "descricao")?,
            arg::<TipoPendencia>(args, "tipo").unwrap_or_default(),
            &arg::<String>(args, "texto").unwrap_or_default(),
        )),
        "nova_pendencia" => json_de(fluxo::nova_pendencia(
            &projeto_permitido(app, args)?,
            &task_id,
            arg::<TipoPendencia>(args, "tipo").unwrap_or_default(),
            &arg::<String>(args, "texto").unwrap_or_default(),
        )),
        "resolver_pendencia" => json_de(fluxo::resolver_pendencia(
            &projeto_permitido(app, args)?,
            &task_id,
            &arg::<String>(args, "pendencia_id")?,
            &arg::<String>(args, "resolucao").unwrap_or_default(),
        )),
        "marcar_criterio" => json_de(fluxo::marcar_criterio(
            &projeto_permitido(app, args)?,
            &task_id,
            &arg::<String>(args, "criterio_id")?,
            arg::<crate::modelo::Marca>(args, "marca")?,
            &fluxo::ProvaDaMarca {
                evidencia: arg(args, "evidencia").unwrap_or_default(),
                ressalva: arg(args, "ressalva").unwrap_or_default(),
                como_rodar: arg(args, "como_rodar").ok(),
            },
        )),
        "registrar_reject" => json_de(fluxo::registrar_reject(&projeto_permitido(app, args)?, &task_id, &arg::<String>(args, "texto")?, &arg::<String>(args, "criterio_id")?, &arg::<String>(args, "esperado").unwrap_or_default())),
        "intervir" => json_de(fluxo::intervir(&projeto_permitido(app, args)?, &task_id, &arg::<String>(args, "texto")?, arg::<bool>(args, "na_spec").unwrap_or(false))),
        "responder_perguntas" => json_de(fluxo::responder_perguntas(&projeto_permitido(app, args)?, &task_id, &arg::<Vec<RespostaPergunta>>(args, "respostas")?)),
        "desativar_nota" => json_de(fluxo::desativar_nota(&projeto_permitido(app, args)?, &task_id, &arg::<String>(args, "nota_id")?)),
        // Para o celular ficar com a cara do PC (mesmo tema e modo).
        "ler_aparencia" => json_de(Ok(crate::aparencia::ler(&app.path().app_config_dir()?))),
        // A Entrada (Jira/GitHub). Com "pasta": a desse projeto (busca na hora se
        // não for o da janela do PC). Sem: a do projeto aberto no PC (apps antigos).
        "ler_entrada" if args.get("pasta").is_some() => {
            let pasta = projeto_permitido(app, args)?;
            json_de(Ok(app.state::<crate::entrada::Entrada>().ver_projeto(&app.path().app_config_dir()?, &pasta)))
        }
        "ler_entrada" => json_de(Ok(app.state::<crate::entrada::Entrada>().ler())),
        "criar_task_de_item" => json_de(fluxo::criar_task_de_item(&projeto_permitido(app, args)?, &arg::<crate::integracoes::ItemExterno>(args, "item")?)),
        "ler_analises" => json_de(Ok(crate::analises::ler(&projeto_permitido(app, args)?))),

        // --- O resto do app de mesa (para controlar este Crivo de outro PC) ----
        "preparar_projeto" => {
            let p = projeto_permitido(app, args)?;
            projeto::preparar(&p, arg::<bool>(args, "criar_claude_md").unwrap_or(false))?;
            json_de(Ok(projeto::resumo(&p)))
        }
        "salvar_config" => {
            let salvo = fluxo::salvar_config(&projeto_permitido(app, args)?, arg(args, "config")?);
            app.state::<crate::entrada::Entrada>().atualizar_agora();
            json_de(salvo)
        }
        "listar_ferramentas" => {
            let config = crate::workspace::config_em_vigor(&projeto_permitido(app, args)?);
            json_de(Ok(crate::ferramentas::catalogo(&config.executavel_claude, &config.executavel_copilot)))
        }
        "salvar_constituicao" => json_de(fluxo::salvar_constituicao(&projeto_permitido(app, args)?, &arg::<String>(args, "texto")?)),
        "decidir_erro_repetido" => json_de(fluxo::decidir_erro_repetido(&projeto_permitido(app, args)?, &arg::<String>(args, "tipo")?, &arg::<String>(args, "artigo")?)),
        "anexar_na_constituicao" => json_de(fluxo::anexar_na_constituicao(&projeto_permitido(app, args)?, &arg::<String>(args, "nome")?, &arg::<String>(args, "conteudo")?)),
        "descrever_anexo" => json_de(fluxo::descrever_anexo(&projeto_permitido(app, args)?, &arg::<String>(args, "nome")?, &arg::<String>(args, "descricao")?)),
        "remover_anexo" => json_de(fluxo::remover_anexo(&projeto_permitido(app, args)?, &arg::<String>(args, "nome")?)),
        "previa_prompt" => json_de(Ok(fluxo::previa_prompt(&projeto_permitido(app, args)?, &app.path().app_config_dir()?, arg(args, "papel")?))),
        // A cópia da skill fica no outro PC: edite lá (aqui só se cria).
        "personalizar_skill" => json_de(fluxo::personalizar_skill(&projeto_permitido(app, args)?, arg(args, "papel")?).map(|c| c.display().to_string())),
        "restaurar_skill" => json_de(fluxo::restaurar_skill(&projeto_permitido(app, args)?, arg(args, "papel")?)),
        "listar_biblioteca" => json_de(Ok(fluxo::listar_biblioteca(&app.path().app_config_dir()?))),
        "salvar_conceito" => json_de(fluxo::salvar_conceito(&app.path().app_config_dir()?, arg(args, "conceito")?)),
        "apagar_conceito" => json_de(fluxo::apagar_conceito(&app.path().app_config_dir()?, &arg::<String>(args, "id")?)),
        "adicionar_exemplo" => json_de(fluxo::adicionar_exemplo(&app.path().app_config_dir()?, &arg::<String>(args, "id")?)),
        "adicionar_pacote" => {
            let projeto = if args["pasta"].is_null() { None } else { Some(projeto_permitido(app, args)?) };
            json_de(fluxo::adicionar_pacote(&app.path().app_config_dir()?, projeto.as_deref()))
        }
        "voltar_atras" => json_de(comandos::desfazer_bloqueando(app, &projeto_permitido(app, args)?, &task_id, arg(args, "refazer")?)),
        "reiniciar" => json_de(comandos::reiniciar_bloqueando(
            app,
            &projeto_permitido(app, args)?,
            &task_id,
            arg::<crate::modelo::Etapa>(args, "etapa")?,
            arg::<bool>(args, "com_codigo").unwrap_or(false),
            arg::<bool>(args, "spec_do_zero").unwrap_or(false),
        )),
        "desfazer_reinicio" => json_de(comandos::desfazer_reinicio_bloqueando(app, &projeto_permitido(app, args)?, &task_id)),
        "definir_tipo" => json_de(fluxo::definir_tipo(&projeto_permitido(app, args)?, &task_id, arg(args, "tipo")?)),
        "gravar_criterio" => json_de(fluxo::gravar_criterio(
            &projeto_permitido(app, args)?,
            &task_id,
            &arg::<String>(args, "texto")?,
            &arg::<String>(args, "criterio_id").unwrap_or_default(),
            &arg(args, "campos")?,
        )),
        "dividir_task" => json_de(fluxo::dividir_task(&projeto_permitido(app, args)?, &task_id, &arg::<Vec<fluxo::ParteDaTask>>(args, "partes")?)),
        "liberar_teto" => json_de(fluxo::liberar_teto(&projeto_permitido(app, args)?, &task_id, arg(args, "teto_usd")?)),
        "esquecer_interrompida" => json_de(fluxo::esquecer_interrompida(&projeto_permitido(app, args)?, &task_id)),
        "exportar_scripts" => json_de(fluxo::exportar_scripts(&projeto_permitido(app, args)?, &task_id, &arg::<String>(args, "destino")?)),
        // O que aconteceu desde a última vez que este celular perguntou (avisos.rs).
        "avisos_novos" => {
            let idioma = crate::i18n::Idioma::do_codigo(&arg::<String>(args, "idioma").unwrap_or_default());
            let novos = crate::avisos::novos(&arg::<String>(args, "sessao").unwrap_or_default(), arg(args, "desde").unwrap_or(0), idioma);
            let mut resposta = serde_json::to_value(novos)?;
            resposta["ocupado"] = json!(app.state::<ProcessoAtual>().ocupado().is_some());
            Ok(resposta)
        }
        "definir_pequena" => json_de(fluxo::definir_pequena(&projeto_permitido(app, args)?, &task_id, arg(args, "pequena")?)),
        "definir_tags" => json_de(fluxo::definir_tags(&projeto_permitido(app, args)?, &task_id, &arg::<Vec<String>>(args, "tags")?)),
        "definir_projetos_da_task" => json_de(fluxo::definir_projetos_da_task(&projeto_permitido(app, args)?, &task_id, arg(args, "projetos")?)),
        "ler_integracoes" => json_de(Ok(crate::integracoes::visao(&app.path().app_config_dir()?))),
        "salvar_integracoes" => {
            let dir = app.path().app_config_dir()?;
            crate::integracoes::gravar_config(&dir, &arg(args, "config")?)?;
            app.state::<crate::entrada::Entrada>().atualizar_agora();
            json_de(Ok(crate::integracoes::visao(&dir)))
        }
        "atualizar_entrada" => {
            app.state::<crate::entrada::Entrada>().atualizar_agora();
            Ok(Value::Null)
        }
        "aplicar_harness" => json_de(crate::analises::aplicar_harness(&projeto_permitido(app, args)?, &arg(args, "partes")?)),
        "painel_do_projeto" => {
            let mut resumo = crate::painel::resumo_dividido(&projeto_permitido(app, args)?)?;
            app.state::<Diario>().no_painel(&mut resumo);
            // Os widgets do Android mandam o idioma do celular (não têm a tradução da tela).
            if let Ok(codigo) = arg::<String>(args, "idioma") {
                // Lá só cabe uma linha: melhor o que o agente pensa do que o arquivo que ele lê.
                if let Some(pensamento) = resumo.pensamentos.first() {
                    resumo.ultima_linha = pensamento.clone();
                }
                crate::painel::traduzir(&mut resumo, crate::i18n::Idioma::do_codigo(&codigo));
            }
            json_de(Ok(resumo))
        }
        // O Copilot no VS Code roda no PC de cá: os botões da espera também.
        "vscode_situacao" => json_de(Ok(crate::copilot::espera_atual())),
        "vscode_reenviar" => json_de(crate::copilot::reenviar()),
        "vscode_abrir" => json_de(crate::copilot::abrir_no_vscode(arg::<bool>(args, "pedido").unwrap_or(false))),
        "vscode_colar_resposta" => json_de(crate::copilot::colar_resposta(&arg::<String>(args, "texto")?)),
        // Nunca pela rede: os valores do ambiente (segredos) e o token do Jira.
        // E abrir arquivos/pastas: abririam na tela do PC de cá, não na de quem pediu.
        "ler_ambiente" | "salvar_ambiente" | "guardar_token_jira" | "esquecer_token_jira" => {
            Err(regra!("Por segurança, o ambiente de teste e o token do Jira só se mexem no próprio PC (a conexão na rede local é HTTP, sem criptografia)."))
        }
        "guardar_webhook" | "esquecer_webhook" | "testar_aviso" | "ler_avisos" | "salvar_avisos" => {
            Err(regra!("Os avisos no Slack e no Teams se configuram no próprio PC: o endereço deles é um segredo."))
        }
        "ler_copias" | "salvar_copias" | "copiar_memoria" | "restaurar_memoria" => Err(regra!("A cópia de segurança se faz e se restaura no próprio PC.")),
        "criar_branch" | "criar_copia" | "tirar_copia" => Err(regra!("A branch e a cópia do código se criam no próprio PC.")),
        "abrir_no_vscode" | "abrir_arquivo" | "abrir_pasta_dados" | "abrir_relatorio" | "escolher_pasta" => Err(regra!("Isso abre no PC de lá: faça no próprio PC.")),
        "gravar_memoria" => json_de(fluxo::gravar_memoria(&projeto_permitido(app, args)?, &task_id, &arg::<Vec<ItemMemoria>>(args, "itens")?)),
        "tabela_evidencias" => json_de(fluxo::tabela_evidencias(&projeto_permitido(app, args)?, &task_id)),
        "parar_execucao" => json_de(Ok(app.state::<ProcessoAtual>().parar())),
        // As que demoram: começam em outra thread e respondem na hora.
        "executar" | "seguir_sozinho" | "rodar_verificacao" | "rodar_scripts_qa" | "rodar_script" | "executar_analise" | "atualizar_com_a_principal" if app.state::<ProcessoAtual>().ocupado().is_some() => {
            let em_andamento = app.state::<ProcessoAtual>().ocupado().unwrap_or_default();
            Err(regra!("Já há uma execução em andamento no PC ({em_andamento})."))
        }
        "executar" => {
            let projeto = projeto_permitido(app, args)?;
            let acao: Acao = arg(args, "acao")?;
            let instrucao: String = arg(args, "instrucao").unwrap_or_default();
            let (app2, id) = (app.clone(), task_id.clone());
            std::thread::spawn(move || {
                let _ = comandos::executar_bloqueando(&app2, &projeto, &id, acao, &instrucao, "celular");
            });
            Ok(json!({ "iniciado": true }))
        }
        "seguir_sozinho" => {
            let projeto = projeto_permitido(app, args)?;
            let (app2, id) = (app.clone(), task_id.clone());
            std::thread::spawn(move || {
                let _ = comandos::piloto_bloqueando(&app2, &projeto, &id, "celular");
            });
            Ok(json!({ "iniciado": true }))
        }
        "rodar_verificacao" => {
            let projeto = projeto_permitido(app, args)?;
            let (app2, id) = (app.clone(), task_id.clone());
            std::thread::spawn(move || {
                let _ = comandos::verificar_bloqueando(&app2, &projeto, &id, "celular");
            });
            Ok(json!({ "iniciado": true }))
        }
        "rodar_scripts_qa" => {
            let projeto = projeto_permitido(app, args)?;
            let (app2, id) = (app.clone(), task_id.clone());
            let criterio = arg::<String>(args, "criterio_id").unwrap_or_default();
            std::thread::spawn(move || {
                let _ = comandos::scripts_bloqueando(&app2, &projeto, &id, &criterio, "celular");
            });
            Ok(json!({ "iniciado": true }))
        }
        "rodar_script" => {
            let projeto = projeto_permitido(app, args)?;
            let (app2, id, nome) = (app.clone(), task_id.clone(), arg::<String>(args, "nome")?);
            let valores: std::collections::BTreeMap<String, String> = arg(args, "valores")?;
            let simular: bool = arg(args, "simular")?;
            std::thread::spawn(move || {
                let _ = comandos::script_bloqueando(&app2, &projeto, &id, &nome, &valores, simular, "celular");
            });
            Ok(json!({ "iniciado": true }))
        }
        "atualizar_com_a_principal" => {
            let (projeto, app2) = (projeto_permitido(app, args)?, app.clone());
            let repositorios: Vec<String> = arg(args, "repositorios").unwrap_or_default();
            std::thread::spawn(move || {
                let _ = comandos::sincronizar_bloqueando(&app2, &projeto, &repositorios, "remoto");
            });
            Ok(json!({ "iniciado": true }))
        }
        "situacao_das_principais" => json_de(Ok(crate::sincronizar::situacao(&projeto_permitido(app, args)?, arg(args, "buscar").unwrap_or(false)))),
        "ultima_atualizacao" => json_de(Ok(crate::sincronizar::ultimo())),
        "executar_analise" => {
            let projeto = projeto_permitido(app, args)?;
            let analise: crate::analises::Analise = arg(args, "analise")?;
            let instrucao: String = arg(args, "instrucao").unwrap_or_default();
            let app2 = app.clone();
            std::thread::spawn(move || {
                let _ = comandos::analise_bloqueando(&app2, &projeto, analise, &instrucao, "remoto");
            });
            Ok(json!({ "iniciado": true }))
        }
        outro => Err(regra!("\"{outro}\" não está disponível pelo acesso remoto.")),
    };
    if resposta.is_ok() && !task_id.is_empty() && !matches!(comando, "abrir_task" | "apagar_task" | "tabela_evidencias" | "exportar_scripts" | "executar" | "seguir_sozinho" | "rodar_verificacao" | "rodar_scripts_qa" | "rodar_script" | "ver_etapa") {
        avisar_mudanca(app, &task_id);
    }
    resposta
}

#[cfg(test)]
mod testes {

    #[test]
    fn convite_tem_endereco_e_codigo_e_vira_qr() {
        assert_eq!(convite("192.168.0.12:7420", "ABCD-EF12"), "crivo://conectar?e=192.168.0.12:7420&c=ABCD-EF12");
        let qr = super::qr_svg(&convite("192.168.0.12:7420", "ABCD-EF12"));
        assert!(qr.starts_with("data:image/svg+xml;base64,"));
    }

    use super::*;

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

    #[test]
    fn diario_entrega_so_as_linhas_novas() {
        let d = Diario::default();
        d.comecar("QA", "001-a");
        d.linha("um");
        d.linha("dois");
        let parte = d.ler(1);
        assert_eq!(parte.linhas, vec!["dois"]);
        assert_eq!(parte.executando.as_deref(), Some("QA"));

        // O que o agente pensa também fica à parte, o mais novo primeiro.
        (1..=6).for_each(|i| d.linha(&format!("{PENSAMENTO}ideia {i}")));
        d.linha("Read a.ts");
        assert_eq!(d.trava().pensamentos, ["ideia 6", "ideia 5", "ideia 4", "ideia 3", "ideia 2"]);
        assert_eq!(d.ler(8).linhas, ["Read a.ts"]);
        d.terminar(Some("falhou".into()));
        let fim = d.ler(0);
        assert!(fim.executando.is_none());
        assert_eq!(fim.erro, "falhou");
        assert_eq!(fim.geracao, 1);
        d.comecar("QA", "001-a");
        assert!(d.trava().pensamentos.is_empty());
    }
}
