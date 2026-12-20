//! Jira e GitHub: de onde vêm as tasks e as issues.
//!
//! Duas camadas de configuração:
//! - **sua** (vale para todos os projetos, na pasta de dados do app):
//!   `integracoes.json` com o endereço do Jira, o jeito de autenticar e o
//!   intervalo de atualização. O **token do Jira** fica no Gerenciador de
//!   Credenciais do Windows (crate `keyring`), nunca num arquivo;
//! - **do projeto** (`projeto.json` › `fontes`): o quadro ou a JQL do Jira e o
//!   repositório (e o filtro) do GitHub.
//!
//! O GitHub vai pelo CLI `gh`, que já guarda o seu login: o app não pede nem
//! guarda token do GitHub.
//!
//! Aqui só se busca e se converte. Quem atualiza ao vivo é `entrada.rs`.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::armazem;
use crate::erro::Resultado;
use crate::modelo::FontesDoProjeto;
use crate::processo::sem_janela;
use crate::regra;

/// Nome do "serviço" no Gerenciador de Credenciais do Windows.
const SERVICO_COFRE: &str = "Crivo · Jira";
/// O nome do cofre quando o app se chamava TaskFlow Lite (veja `ler_token`).
const SERVICO_COFRE_ANTIGO: &str = "TaskFlow Lite · Jira";

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AutenticacaoJira {
    /// Token pessoal (Jira Server / Data Center): `Authorization: Bearer <token>`.
    #[default]
    Bearer,
    /// E-mail + API token (Jira Cloud): `Authorization: Basic base64(email:token)`.
    Basico,
}

/// A sua configuração (pasta de dados do app). Sem o token.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct ConfigIntegracoes {
    /// Ex.: `https://suaempresa.atlassian.net` ou `https://jira.suaempresa.com`.
    pub jira_url: String,
    pub jira_autenticacao: AutenticacaoJira,
    /// Só no Jira Cloud (autenticação básica).
    pub jira_email: String,
    /// De quanto em quanto tempo a Entrada se atualiza sozinha.
    pub intervalo_segundos: u64,
}

impl Default for ConfigIntegracoes {
    fn default() -> Self {
        Self { jira_url: String::new(), jira_autenticacao: AutenticacaoJira::Bearer, jira_email: String::new(), intervalo_segundos: 60 }
    }
}

/// O que a tela de Integrações mostra.
#[derive(Serialize, Clone, Debug)]
pub struct VisaoIntegracoes {
    pub config: ConfigIntegracoes,
    /// Há um token do Jira guardado no cofre?
    pub jira_token_guardado: bool,
    /// Situação do `gh` (logado? com que conta?).
    pub github: String,
    pub github_pronto: bool,
}

fn arquivo(dir_app: &Path) -> std::path::PathBuf {
    dir_app.join("integracoes.json")
}

pub fn ler_config(dir_app: &Path) -> ConfigIntegracoes {
    serde_json::from_str(&armazem::ler_ou_vazio(&arquivo(dir_app))).unwrap_or_default()
}

pub fn gravar_config(dir_app: &Path, c: &ConfigIntegracoes) -> Resultado<()> {
    if c.intervalo_segundos < 15 {
        return Err(regra!("O intervalo mínimo é de 15 segundos (o Jira e o GitHub limitam pedidos)."));
    }
    armazem::gravar(&arquivo(dir_app), &serde_json::to_string_pretty(c)?)
}

// --- Token do Jira no cofre do sistema -------------------------------------

fn entrada_cofre(jira_url: &str) -> Resultado<keyring::Entry> {
    // Uma credencial por endereço do Jira (dá para trocar de Jira sem perder a outra).
    keyring::Entry::new(SERVICO_COFRE, jira_url.trim()).map_err(|e| regra!("Cofre de senhas indisponível: {e}"))
}

pub fn guardar_token(jira_url: &str, token: &str) -> Resultado<()> {
    if jira_url.trim().is_empty() {
        return Err(regra!("Informe o endereço do Jira antes do token."));
    }
    entrada_cofre(jira_url)?.set_password(token.trim()).map_err(|e| regra!("Não consegui guardar o token: {e}"))
}

pub fn esquecer_token(jira_url: &str) {
    if let Ok(e) = entrada_cofre(jira_url) {
        let _ = e.delete_credential();
    }
}

fn ler_token(jira_url: &str) -> Option<String> {
    if let Ok(token) = entrada_cofre(jira_url).ok()?.get_password() {
        return Some(token);
    }
    // Guardado quando o app se chamava TaskFlow Lite: passa para o nome novo.
    let antigo = keyring::Entry::new(SERVICO_COFRE_ANTIGO, jira_url.trim()).ok()?;
    let token = antigo.get_password().ok()?;
    if guardar_token(jira_url, &token).is_ok() {
        let _ = antigo.delete_credential();
    }
    Some(token)
}

pub fn visao(dir_app: &Path) -> VisaoIntegracoes {
    let config = ler_config(dir_app);
    let (github_pronto, github) = situacao_gh();
    VisaoIntegracoes { jira_token_guardado: !config.jira_url.is_empty() && ler_token(&config.jira_url).is_some(), config, github, github_pronto }
}

// ---------------------------------------------------------------------------
// O item que a Entrada mostra (uma task do Jira ou uma issue do GitHub)
// ---------------------------------------------------------------------------

/// `Origem` é o enum do modelo (a task também guarda de onde veio).
pub use crate::modelo::OrigemExterna as Origem;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ItemExterno {
    pub origem: Origem,
    /// `PROJ-123` ou `#42`.
    pub chave: String,
    pub titulo: String,
    /// Status do Jira ou `open`/`closed` do GitHub.
    pub estado: String,
    pub tipo: String,
    pub responsavel: String,
    pub etiquetas: Vec<String>,
    /// RFC 3339, como veio da fonte (serve para saber se mudou).
    pub atualizado_em: String,
    pub url: String,
    /// A descrição já em Markdown (vira o Contexto da spec ao criar a task).
    pub descricao: String,
}

// ---------------------------------------------------------------------------
// Jira
// ---------------------------------------------------------------------------

const CAMPOS_JIRA: &str = "summary,status,assignee,updated,description,issuetype,labels";

/// Busca as tasks do quadro (ou da JQL) do projeto.
pub fn buscar_jira(dir_app: &Path, fontes: &FontesDoProjeto) -> Resultado<Vec<ItemExterno>> {
    let config = ler_config(dir_app);
    if config.jira_url.trim().is_empty() {
        return Err(regra!("Configure o Jira em Integrações (endereço e token)."));
    }
    let token = ler_token(&config.jira_url).ok_or_else(|| regra!("Falta o token do Jira (Integrações)."))?;
    let base = config.jira_url.trim().trim_end_matches('/');
    let autorizacao = match config.jira_autenticacao {
        AutenticacaoJira::Bearer => format!("Bearer {token}"),
        AutenticacaoJira::Basico => format!("Basic {}", base64(&format!("{}:{token}", config.jira_email.trim()))),
    };
    let jql = if fontes.jira_jql.trim().is_empty() { "ORDER BY updated DESC".to_string() } else { fontes.jira_jql.trim().to_string() };

    let pedir = |url: &str| -> Resultado<Value> {
        let resposta = ureq::get(url)
            .set("Authorization", &autorizacao)
            .set("Accept", "application/json")
            .timeout(Duration::from_secs(20))
            .call();
        match resposta {
            Ok(r) => r.into_json::<Value>().map_err(|e| regra!("Resposta inválida do Jira: {e}")),
            Err(ureq::Error::Status(401 | 403, _)) => Err(regra!("O Jira recusou o token (401/403). Confira o token e o tipo de autenticação.")),
            Err(ureq::Error::Status(codigo, r)) => {
                let corpo = r.into_string().unwrap_or_default();
                Err(regra!("O Jira respondeu {codigo}: {}", corpo.chars().take(200).collect::<String>()))
            }
            Err(e) => Err(regra!("Não alcancei o Jira: {e}")),
        }
    };

    let consulta = format!("jql={}&fields={CAMPOS_JIRA}&maxResults=50", codificar_url(&jql));
    let json = if !fontes.jira_quadro.trim().is_empty() {
        // Quadro: a API Agile devolve as tasks do board (com a JQL como filtro extra).
        pedir(&format!("{base}/rest/agile/1.0/board/{}/issue?{consulta}", fontes.jira_quadro.trim()))?
    } else {
        // JQL: o Jira Cloud novo usa /search/jql; o Server/DC, /search.
        pedir(&format!("{base}/rest/api/2/search/jql?{consulta}")).or_else(|_| pedir(&format!("{base}/rest/api/2/search?{consulta}")))?
    };
    Ok(json["issues"].as_array().map(|lista| lista.iter().map(|i| item_do_jira(base, i)).collect()).unwrap_or_default())
}

fn item_do_jira(base: &str, issue: &Value) -> ItemExterno {
    let f = &issue["fields"];
    let chave = issue["key"].as_str().unwrap_or_default().to_string();
    ItemExterno {
        origem: Origem::Jira,
        url: format!("{base}/browse/{chave}"),
        chave,
        titulo: f["summary"].as_str().unwrap_or_default().to_string(),
        estado: f["status"]["name"].as_str().unwrap_or_default().to_string(),
        tipo: f["issuetype"]["name"].as_str().unwrap_or_default().to_string(),
        responsavel: f["assignee"]["displayName"].as_str().unwrap_or_default().to_string(),
        etiquetas: f["labels"].as_array().map(|l| l.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default(),
        atualizado_em: f["updated"].as_str().unwrap_or_default().to_string(),
        descricao: match &f["description"] {
            Value::String(wiki) => wiki_para_markdown(wiki),
            adf @ Value::Object(_) => adf_para_markdown(adf),
            _ => String::new(),
        },
    }
}

/// O texto "wiki" do Jira Server (API v2) para Markdown: o essencial.
pub fn wiki_para_markdown(wiki: &str) -> String {
    let mut saida = Vec::new();
    let mut em_codigo = false;
    for linha in wiki.lines() {
        let t = linha.trim_end();
        if t.starts_with("{code") || t.starts_with("{noformat") {
            em_codigo = !em_codigo;
            saida.push("```".to_string());
            continue;
        }
        if em_codigo {
            saida.push(t.to_string());
            continue;
        }
        // h1. Título → # Título
        let convertida = if let Some(n) = (1..=6).find(|n| t.starts_with(&format!("h{n}. "))) {
            format!("{} {}", "#".repeat(n), &t[4..])
        } else if let Some(resto) = t.strip_prefix("# ") {
            format!("1. {resto}")
        } else if let Some(resto) = t.strip_prefix("* ") {
            format!("- {resto}")
        } else {
            t.to_string()
        };
        // *negrito* → **negrito**; {{código}} → `código`
        saida.push(convertida.replace("{{", "`").replace("}}", "`"));
    }
    saida.join("\n").trim().to_string()
}

/// O ADF (formato do Jira Cloud, API v3) para Markdown: parágrafos, títulos,
/// listas e código. O resto vira o texto que tiver dentro.
pub fn adf_para_markdown(no: &Value) -> String {
    fn texto(no: &Value) -> String {
        if let Some(t) = no["text"].as_str() {
            return t.to_string();
        }
        no["content"].as_array().map(|c| c.iter().map(texto).collect::<String>()).unwrap_or_default()
    }
    fn bloco(no: &Value, saida: &mut Vec<String>, prefixo: &str) {
        match no["type"].as_str().unwrap_or_default() {
            "doc" => no["content"].as_array().into_iter().flatten().for_each(|c| bloco(c, saida, prefixo)),
            "heading" => saida.push(format!("{} {}", "#".repeat(no["attrs"]["level"].as_u64().unwrap_or(2) as usize), texto(no))),
            "bulletList" | "orderedList" => {
                let marcador = if no["type"] == "bulletList" { "- " } else { "1. " };
                for item in no["content"].as_array().into_iter().flatten() {
                    saida.push(format!("{prefixo}{marcador}{}", texto(item)));
                }
            }
            "codeBlock" => saida.push(format!("```\n{}\n```", texto(no))),
            _ => {
                let t = texto(no);
                if !t.trim().is_empty() {
                    saida.push(t);
                }
            }
        }
    }
    let mut saida = Vec::new();
    bloco(no, &mut saida, "");
    saida.join("\n\n")
}

/// Codifica um texto para ir na URL (JQL tem espaço, aspas, `=`…).
fn codificar_url(texto: &str) -> String {
    texto
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Base64 padrão (para a autenticação básica). Pequeno o bastante para não pedir crate.
pub fn base64(texto: &str) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let b = texto.as_bytes();
    let mut s = String::new();
    for bloco in b.chunks(3) {
        let n = (u32::from(bloco[0]) << 16) | (u32::from(*bloco.get(1).unwrap_or(&0)) << 8) | u32::from(*bloco.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= bloco.len() {
                s.push(T[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

// ---------------------------------------------------------------------------
// GitHub (pelo CLI `gh`, que já tem o seu login)
// ---------------------------------------------------------------------------

/// (pronto, texto para a tela)
fn situacao_gh() -> (bool, String) {
    let mut cmd = Command::new("gh");
    cmd.args(["auth", "status"]);
    match sem_janela(&mut cmd).output() {
        Ok(saida) => {
            let texto = format!("{}{}", String::from_utf8_lossy(&saida.stdout), String::from_utf8_lossy(&saida.stderr));
            let conta = texto.lines().find_map(|l| l.split("account ").nth(1)).map(|c| c.split_whitespace().next().unwrap_or("").to_string());
            match (saida.status.success(), conta) {
                (true, Some(c)) => (true, format!("Logado no GitHub como {c} (pelo gh)")),
                (true, None) => (true, "Logado no GitHub (pelo gh)".into()),
                _ => (false, "O gh não está logado: rode `gh auth login` no terminal.".into()),
            }
        }
        Err(_) => (false, "GitHub CLI (`gh`) não encontrado: instale em https://cli.github.com".into()),
    }
}

pub fn buscar_github(fontes: &FontesDoProjeto) -> Resultado<Vec<ItemExterno>> {
    let repo = fontes.github_repositorio.trim();
    if repo.is_empty() {
        return Ok(Vec::new());
    }
    let mut cmd = Command::new("gh");
    cmd.args(["issue", "list", "--repo", repo, "--limit", "50", "--json", "number,title,state,labels,assignees,updatedAt,url,body"]);
    if !fontes.github_filtro.trim().is_empty() {
        cmd.args(["--search", fontes.github_filtro.trim()]);
    }
    let saida = sem_janela(&mut cmd).output().map_err(|e| regra!("Não consegui rodar o gh: {e}"))?;
    if !saida.status.success() {
        return Err(regra!("gh: {}", String::from_utf8_lossy(&saida.stderr).trim()));
    }
    let lista: Value = serde_json::from_slice(&saida.stdout)?;
    Ok(lista.as_array().map(|l| l.iter().map(item_do_github).collect()).unwrap_or_default())
}

fn item_do_github(i: &Value) -> ItemExterno {
    ItemExterno {
        origem: Origem::Github,
        chave: format!("#{}", i["number"].as_u64().unwrap_or(0)),
        titulo: i["title"].as_str().unwrap_or_default().to_string(),
        estado: i["state"].as_str().unwrap_or_default().to_lowercase(),
        tipo: "issue".into(),
        responsavel: i["assignees"].as_array().and_then(|a| a.first()).and_then(|a| a["login"].as_str()).unwrap_or_default().to_string(),
        etiquetas: i["labels"].as_array().map(|l| l.iter().filter_map(|x| x["name"].as_str().map(str::to_string)).collect()).unwrap_or_default(),
        atualizado_em: i["updatedAt"].as_str().unwrap_or_default().to_string(),
        url: i["url"].as_str().unwrap_or_default().to_string(),
        descricao: i["body"].as_str().unwrap_or_default().to_string(),
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

    #[test]
    fn base64_igual_ao_padrao() {
        assert_eq!(base64("a@b.com:tok"), "YUBiLmNvbTp0b2s=");
        assert_eq!(base64("ab"), "YWI=");
        assert_eq!(base64("abc"), "YWJj");
    }

    #[test]
    fn jql_vai_codificada_na_url() {
        assert_eq!(codificar_url("project = ABC AND status != \"Done\""), "project%20%3D%20ABC%20AND%20status%20%21%3D%20%22Done%22");
    }

    #[test]
    fn wiki_do_jira_vira_markdown() {
        let md = wiki_para_markdown("h2. Critérios\n* entra com {{email}}\n{code}\nx = 1\n{code}");
        assert_eq!(md, "## Critérios\n- entra com `email`\n```\nx = 1\n```");
    }

    #[test]
    fn adf_do_jira_cloud_vira_markdown() {
        let adf = json!({"type":"doc","content":[
            {"type":"heading","attrs":{"level":2},"content":[{"type":"text","text":"Objetivo"}]},
            {"type":"paragraph","content":[{"type":"text","text":"Filtrar por data."}]},
            {"type":"bulletList","content":[{"type":"listItem","content":[{"type":"paragraph","content":[{"type":"text","text":"um"}]}]}]}
        ]});
        assert_eq!(adf_para_markdown(&adf), "## Objetivo\n\nFiltrar por data.\n\n- um");
    }

    #[test]
    fn issue_do_jira_e_do_github_viram_item() {
        let j = item_do_jira("https://j", &json!({"key":"ABC-1","fields":{"summary":"S","status":{"name":"To Do"},"updated":"2026-12-20T10:00:00.000-0300","description":"h1. T"}}));
        assert_eq!((j.chave.as_str(), j.estado.as_str(), j.url.as_str(), j.descricao.as_str()), ("ABC-1", "To Do", "https://j/browse/ABC-1", "# T"));
        let g = item_do_github(&json!({"number":42,"title":"Bug","state":"OPEN","labels":[{"name":"bug"}],"assignees":[{"login":"lucas"}],"updatedAt":"x","url":"u","body":"b"}));
        assert_eq!((g.chave.as_str(), g.estado.as_str(), g.responsavel.as_str()), ("#42", "open", "lucas"));
        assert_eq!(g.etiquetas, vec!["bug"]);
    }
}
