//! Avisar fora do PC que algo espera você: num canal do Slack ou do Teams (um webhook
//! que você cria lá) e no app do celular, que pergunta ao PC (`novos`).
//!
//! O que sai: o nome do projeto, o título da task e uma frase ("Um agente tem uma
//! pergunta para você."). Nunca o texto do erro, código, spec ou resposta de agente.
//!
//! O endereço do webhook é um segredo: quem o tem escreve no canal. Fica no
//! Gerenciador de Credenciais do Windows, como o token do Jira.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::armazem;
use crate::erro::Resultado;
use crate::i18n::{self, Idioma};
use crate::modelo::agora;
use crate::regra;

const SERVICO_COFRE: &str = "Crivo · Avisos";
const CONTA: &str = "webhook";

/// Quantos avisos o celular ainda encontra.
const GUARDA: usize = 30;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TipoDeAviso {
    Pergunta,
    Falhou,
    Terminou,
}

/// Quando avisar no Slack ou no Teams.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct ConfigAvisos {
    pub perguntas: bool,
    pub falhas: bool,
    pub fins: bool,
    /// Só se você não estiver com o Crivo na frente.
    pub so_longe: bool,
}

impl Default for ConfigAvisos {
    fn default() -> Self {
        Self { perguntas: true, falhas: true, fins: true, so_longe: true }
    }
}

impl ConfigAvisos {
    fn quer(&self, tipo: TipoDeAviso) -> bool {
        match tipo {
            TipoDeAviso::Pergunta => self.perguntas,
            TipoDeAviso::Falhou => self.falhas,
            TipoDeAviso::Terminou => self.fins,
        }
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct VisaoAvisos {
    pub config: ConfigAvisos,
    /// "Slack" ou "Teams", se há um webhook guardado. O endereço não sai daqui.
    pub canal: Option<&'static str>,
    /// Por que o último aviso não chegou (vazio = chegou, ou não houve).
    pub ultimo_erro: String,
}

/// Um aviso, em português (cada destino traduz).
#[derive(Clone, Debug, Default, Serialize)]
pub struct Aviso {
    /// A ordem, para o celular saber o que já mostrou.
    pub n: u64,
    pub em: String,
    pub projeto: String,
    pub pasta: String,
    pub task_id: String,
    pub titulo: String,
    pub texto: String,
}

// --- Configuração e endereço -------------------------------------------------

fn arquivo(dir_app: &Path) -> std::path::PathBuf {
    dir_app.join("avisos.json")
}

pub fn ler_config(dir_app: &Path) -> ConfigAvisos {
    serde_json::from_str(&armazem::ler_ou_vazio(&arquivo(dir_app))).unwrap_or_default()
}

pub fn gravar_config(dir_app: &Path, c: &ConfigAvisos) -> Resultado<()> {
    armazem::gravar(&arquivo(dir_app), &serde_json::to_string_pretty(c)?)
}

static ULTIMO_ERRO: Mutex<String> = Mutex::new(String::new());

fn anotar_erro(erro: String) {
    *ULTIMO_ERRO.lock().unwrap_or_else(|e| e.into_inner()) = erro;
}

pub fn visao(dir_app: &Path) -> VisaoAvisos {
    VisaoAvisos {
        config: ler_config(dir_app),
        canal: ler_webhook().and_then(|u| Canal::do_endereco(&u)).map(Canal::nome),
        ultimo_erro: ULTIMO_ERRO.lock().unwrap_or_else(|e| e.into_inner()).clone(),
    }
}

fn cofre() -> Resultado<keyring::Entry> {
    keyring::Entry::new(SERVICO_COFRE, CONTA).map_err(|e| regra!("Cofre de senhas indisponível: {e}"))
}

pub fn guardar_webhook(endereco: &str) -> Resultado<()> {
    let endereco = endereco.trim();
    Canal::do_endereco(endereco).ok_or_else(|| regra!("Este não é um endereço de webhook do Slack (hooks.slack.com) nem do Teams (…logic.azure.com, …powerplatform.com ou …webhook.office.com)."))?;
    cofre()?.set_password(endereco).map_err(|e| regra!("Não consegui guardar o endereço: {e}"))?;
    anotar_erro(String::new());
    Ok(())
}

pub fn esquecer_webhook() {
    if let Ok(e) = cofre() {
        let _ = e.delete_credential();
    }
    anotar_erro(String::new());
}

fn ler_webhook() -> Option<String> {
    cofre().ok()?.get_password().ok()
}

// --- O envio -------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Canal {
    Slack,
    Teams,
}

impl Canal {
    /// Só `https` e só os endereços dos dois: um erro de digitação não manda o nome da
    /// task para um desconhecido.
    fn do_endereco(endereco: &str) -> Option<Canal> {
        let resto = endereco.strip_prefix("https://")?;
        let dominio = resto.split(['/', '?', '#']).next()?.to_ascii_lowercase();
        // O Teams (Logic Apps) escreve a porta padrão no endereço; outra não é dele.
        let dominio = dominio.strip_suffix(":443").unwrap_or(&dominio);
        if dominio.contains(['@', ':']) || !resto.contains('/') {
            return None;
        }
        if dominio == "hooks.slack.com" || dominio == "hooks.slack-gov.com" {
            return Some(Canal::Slack);
        }
        let do_teams = [".logic.azure.com", ".api.powerplatform.com", ".webhook.office.com"].iter().any(|d| dominio.ends_with(d));
        do_teams.then_some(Canal::Teams)
    }

    fn nome(self) -> &'static str {
        match self {
            Canal::Slack => "Slack",
            Canal::Teams => "Teams",
        }
    }

    fn corpo(self, a: &Aviso, idioma: Idioma) -> Value {
        let texto = i18n::traduzir(&a.texto, idioma);
        match self {
            // O Slack lê `&`, `<` e `>` como marcação (`<!channel>` avisaria todo mundo).
            Canal::Slack => {
                let limpo = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
                json!({ "text": format!("*{}* · {}\n{}", limpo(&a.titulo), limpo(&a.projeto), limpo(&texto)) })
            }
            Canal::Teams => json!({
                "type": "message",
                "attachments": [{
                    "contentType": "application/vnd.microsoft.card.adaptive",
                    "content": {
                        "$schema": "http://adaptivecards.io/schemas/adaptive-card.json",
                        "type": "AdaptiveCard",
                        "version": "1.4",
                        "body": [
                            { "type": "TextBlock", "text": a.titulo, "weight": "Bolder", "wrap": true },
                            { "type": "TextBlock", "text": a.projeto, "isSubtle": true, "spacing": "None", "wrap": true },
                            { "type": "TextBlock", "text": texto, "wrap": true },
                        ],
                    },
                }],
            }),
        }
    }
}

fn enviar(endereco: &str, a: &Aviso) -> Resultado<()> {
    let canal = Canal::do_endereco(endereco).ok_or_else(|| regra!("O endereço guardado não é do Slack nem do Teams."))?;
    let resposta = crate::rede::agente().post(endereco).timeout(Duration::from_secs(15)).send_json(canal.corpo(a, i18n::atual()));
    // O endereço é segredo, e o erro do ureq o traz: aqui só o que interessa.
    match resposta {
        Ok(_) => Ok(()),
        Err(ureq::Error::Status(codigo, _)) => Err(regra!("O {} recusou o aviso (código {codigo}). Confira se o webhook ainda existe.", canal.nome())),
        Err(ureq::Error::Transport(e)) => Err(regra!("Não alcancei o {} ({}).", canal.nome(), e.kind())),
    }
}

/// O botão "Mandar um teste".
pub fn testar() -> Resultado<()> {
    let endereco = ler_webhook().ok_or_else(|| regra!("Guarde o endereço do webhook primeiro."))?;
    let aviso = Aviso { projeto: "Crivo".into(), titulo: "Teste".into(), texto: "Os avisos do Crivo vão chegar aqui.".into(), ..Default::default() };
    let resultado = enviar(&endereco, &aviso);
    anotar_erro(resultado.as_ref().err().map(|e| e.to_string()).unwrap_or_default());
    resultado
}

/// Guarda o aviso para o celular e, se for o caso, manda ao canal (em outra thread: a
/// internet pode demorar, e a task não tem que esperar).
pub fn avisar(dir_app: &Path, tipo: TipoDeAviso, mut aviso: Aviso, janela_na_frente: bool) {
    aviso.em = agora();
    caixa().guardar(aviso.clone());
    let config = ler_config(dir_app);
    if !config.quer(tipo) || (config.so_longe && janela_na_frente) {
        return;
    }
    std::thread::spawn(move || {
        if let Some(endereco) = ler_webhook() {
            anotar_erro(enviar(&endereco, &aviso).err().map(|e| e.to_string()).unwrap_or_default());
        }
    });
}

// --- A caixa que o celular lê -------------------------------------------------

struct Caixa {
    /// Muda a cada vez que o app abre: os números recomeçam.
    sessao: String,
    avisos: Mutex<(u64, VecDeque<Aviso>)>,
}

fn caixa() -> &'static Caixa {
    static CAIXA: OnceLock<Caixa> = OnceLock::new();
    CAIXA.get_or_init(|| Caixa { sessao: chrono::Local::now().timestamp_millis().to_string(), avisos: Mutex::default() })
}

impl Caixa {
    fn guardar(&self, mut aviso: Aviso) {
        let mut a = self.avisos.lock().unwrap_or_else(|e| e.into_inner());
        a.0 += 1;
        aviso.n = a.0;
        if a.1.len() == GUARDA {
            a.1.pop_front();
        }
        a.1.push_back(aviso);
    }
}

/// O que o celular recebe quando pergunta.
#[derive(Serialize, Clone, Debug)]
pub struct Novos {
    pub sessao: String,
    pub ultimo: u64,
    pub avisos: Vec<Aviso>,
}

/// Os avisos depois do `desde`. Com outra `sessao` (o PC reiniciou), todos.
pub fn novos(sessao: &str, desde: u64, idioma: Idioma) -> Novos {
    let c = caixa();
    let desde = if sessao == c.sessao { desde } else { 0 };
    let a = c.avisos.lock().unwrap_or_else(|e| e.into_inner());
    let avisos = a.1.iter().filter(|x| x.n > desde).cloned().map(|x| Aviso { texto: i18n::traduzir(&x.texto, idioma), ..x }).collect();
    Novos { sessao: c.sessao.clone(), ultimo: a.0, avisos }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_aceita_os_enderecos_do_slack_e_do_teams() {
        assert_eq!(Canal::do_endereco("https://hooks.slack.com/services/T/B/x"), Some(Canal::Slack));
        for teams in ["https://prod-1.westus.logic.azure.com:443/x", "https://a.webhook.office.com/webhookb2/x", "https://b.api.powerplatform.com/x"] {
            assert_eq!(Canal::do_endereco(teams), Some(Canal::Teams), "{teams}");
        }
        for ruim in ["http://hooks.slack.com/x", "https://hooks.slack.com.mal.com/x", "https://hooks.slack.com@mal.com/x", "https://mal.com/hooks.slack.com", "https://hooks.slack.com:8080/x", "https://hooks.slack.com", ""] {
            assert_eq!(Canal::do_endereco(ruim), None, "{ruim}");
        }
    }

    #[test]
    fn o_titulo_nao_vira_marcacao_no_slack() {
        let a = Aviso { titulo: "<!channel> A&B".into(), projeto: "loja".into(), texto: "Terminou.".into(), ..Default::default() };
        assert_eq!(Canal::Slack.corpo(&a, Idioma::Pt)["text"], "*&lt;!channel&gt; A&amp;B* · loja\nTerminou.");
        assert_eq!(Canal::Teams.corpo(&a, Idioma::Pt)["attachments"][0]["content"]["body"][0]["text"], "<!channel> A&B");
    }

    #[test]
    fn o_celular_recebe_so_os_novos() {
        let c = Caixa { sessao: "s".into(), avisos: Mutex::default() };
        for _ in 0..GUARDA + 5 {
            c.guardar(Aviso::default());
        }
        let a = c.avisos.lock().unwrap();
        assert_eq!((a.0, a.1.len(), a.1[0].n), (GUARDA as u64 + 5, GUARDA, 6));
    }
}
