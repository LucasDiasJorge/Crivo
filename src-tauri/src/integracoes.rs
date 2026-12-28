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

pub mod anexos;
pub mod jira;

use std::path::Path;
use std::process::Command;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::armazem;
use crate::erro::Resultado;
use crate::modelo::FontesDoProjeto;
use crate::processo::sem_janela;
use crate::regra;

/// Nome do "serviço" no Gerenciador de Credenciais do Windows.
const SERVICO_COFRE: &str = "Crivo · Jira";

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
    entrada_cofre(jira_url).ok()?.get_password().ok()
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

/// As issues do repositório do projeto, com o filtro dele.
pub fn buscar_github(fontes: &FontesDoProjeto) -> Resultado<Vec<ItemExterno>> {
    let filtro = fontes.github_filtro.trim();
    listar_issues(fontes, if filtro.is_empty() { vec![] } else { vec!["--search", filtro] })
}

/// Procura em todas as issues do repositório, abertas e fechadas, sem o filtro do projeto.
pub fn procurar_github(fontes: &FontesDoProjeto, texto: &str) -> Resultado<Vec<ItemExterno>> {
    listar_issues(fontes, vec!["--state", "all", "--search", &(texto.replace(['"', ':'], " ") + " in:title")])
}

fn listar_issues(fontes: &FontesDoProjeto, quais: Vec<&str>) -> Resultado<Vec<ItemExterno>> {
    let repo = fontes.github_repositorio.trim();
    if repo.is_empty() {
        return Ok(Vec::new());
    }
    let mut cmd = Command::new("gh");
    cmd.args(["issue", "list", "--repo", repo, "--limit", "50", "--json", "number,title,state,labels,assignees,updatedAt,url,body"]).args(quais);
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
    fn issue_do_github_vira_item() {
        let g = item_do_github(&json!({"number":42,"title":"Bug","state":"OPEN","labels":[{"name":"bug"}],"assignees":[{"login":"lucas"}],"updatedAt":"x","url":"u","body":"b"}));
        assert_eq!((g.chave.as_str(), g.estado.as_str(), g.responsavel.as_str()), ("#42", "open", "lucas"));
        assert_eq!(g.etiquetas, vec!["bug"]);
    }
}
