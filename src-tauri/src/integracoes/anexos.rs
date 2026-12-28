//! Os anexos de uma task do Jira ou de uma issue do GitHub: quais são e como baixar.
//!
//! O Jira tem uma lista deles (`jira::anexos`). O GitHub não: são links no texto da issue e
//! dos comentários. Quem guarda no projeto é `anexos_da_task.rs`.

use std::io::Read;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use serde_json::Value;

use super::{jira, Origem};
use crate::erro::Resultado;
use crate::modelo::VinculoExterno;
use crate::processo::sem_janela;
use crate::{rede, regra};

pub const MAXIMO_DE_BYTES: u64 = 10 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct AnexoExterno {
    /// Sem extensão quando a fonte não diz (as imagens do GitHub): ela sai do tipo, ao baixar.
    pub nome: String,
    pub url: String,
    /// O cabeçalho `Authorization`. Só para o endereço da própria fonte: ao ser mandado para
    /// outro (o depósito de arquivos), o ureq não o leva.
    pub autorizacao: Option<String>,
    pub bytes: Option<u64>,
}

pub struct Baixado {
    pub conteudo: Vec<u8>,
    /// Ex.: `image/png`.
    pub tipo: String,
}

pub fn listar(dir_app: &Path, vinculo: &VinculoExterno) -> Resultado<Vec<AnexoExterno>> {
    match vinculo.origem {
        Origem::Jira => jira::anexos(dir_app, vinculo),
        Origem::Github => do_github(&vinculo.url),
    }
}

pub fn baixar(anexo: &AnexoExterno) -> Resultado<Baixado> {
    baixar_com(rede::agente(), anexo)
}

pub(super) fn baixar_com(agente: &ureq::Agent, anexo: &AnexoExterno) -> Resultado<Baixado> {
    let grande = || regra!("Passa de 10 MB.");
    if anexo.bytes.is_some_and(|b| b > MAXIMO_DE_BYTES) {
        return Err(grande());
    }
    let mut pedido = agente.get(&anexo.url).timeout(Duration::from_secs(30));
    if let Some(a) = &anexo.autorizacao {
        pedido = pedido.set("Authorization", a);
    }
    // Só o tipo do erro: a mensagem inteira traz o endereço assinado do arquivo.
    let resposta = pedido.call().map_err(|e| match e {
        ureq::Error::Status(codigo, _) => regra!("O servidor respondeu {codigo}."),
        ureq::Error::Transport(t) => regra!("Não consegui baixar: {}", t.kind()),
    })?;
    let tipo = resposta.content_type().to_lowercase();
    if tipo == "text/html" && !anexo.nome.to_lowercase().ends_with(".html") {
        return Err(regra!("Veio uma página no lugar do arquivo: confira o seu acesso."));
    }
    let mut conteudo = Vec::new();
    resposta.into_reader().take(MAXIMO_DE_BYTES + 1).read_to_end(&mut conteudo).map_err(|_| regra!("O arquivo chegou incompleto."))?;
    if conteudo.len() as u64 > MAXIMO_DE_BYTES {
        return Err(grande());
    }
    Ok(Baixado { conteudo, tipo })
}

fn gh(args: &[&str]) -> Resultado<Vec<u8>> {
    let mut cmd = Command::new("gh");
    cmd.args(args);
    let saida = sem_janela(&mut cmd).output().map_err(|e| regra!("Não consegui rodar o gh: {e}"))?;
    if !saida.status.success() {
        return Err(regra!("gh: {}", String::from_utf8_lossy(&saida.stderr).trim()));
    }
    Ok(saida.stdout)
}

fn do_github(url: &str) -> Resultado<Vec<AnexoExterno>> {
    let issue: Value = serde_json::from_slice(&gh(&["issue", "view", url, "--json", "body,comments"])?)?;
    let comentarios = issue["comments"].as_array().into_iter().flatten().map(|c| &c["body"]);
    let texto = std::iter::once(&issue["body"]).chain(comentarios).filter_map(Value::as_str).collect::<Vec<_>>().join("\n");
    let mut lista = links_de_anexos(&texto);
    if lista.iter().any(|a| no_github(&a.url)) {
        // O login do `gh` abre os anexos de um repositório privado. Fica só na memória.
        let token = gh(&["auth", "token"]).map(|t| format!("Bearer {}", String::from_utf8_lossy(&t).trim())).ok();
        lista.iter_mut().filter(|a| no_github(&a.url)).for_each(|a| a.autorizacao = token.clone());
    }
    Ok(lista)
}

fn no_github(url: &str) -> bool {
    url.starts_with("https://github.com/")
}

/// Os links que o GitHub cria quando alguém arrasta um arquivo para a issue. Outros links
/// (um site, um pull request) não são anexos.
fn links_de_anexos(texto: &str) -> Vec<AnexoExterno> {
    let mut lista: Vec<AnexoExterno> = Vec::new();
    for (inicio, _) in texto.match_indices("https://") {
        let url = texto[inicio..].split(|c: char| c.is_whitespace() || "()<>[]\"'`\\".contains(c)).next().unwrap_or_default();
        if !eh_anexo(url) || lista.iter().any(|a| a.url == url) {
            continue;
        }
        let ultimo = url.split(['?', '#']).next().unwrap_or_default().rsplit('/').next().unwrap_or_default();
        let nome = if ultimo.contains('.') { ultimo.to_string() } else { "anexo-".to_string() + &(lista.len() + 1).to_string() };
        lista.push(AnexoExterno { nome, url: url.to_string(), autorizacao: None, bytes: None });
    }
    lista
}

fn eh_anexo(url: &str) -> bool {
    if url.contains("/../") {
        return false;
    }
    if let Some(caminho) = url.strip_prefix("https://github.com/") {
        let partes: Vec<&str> = caminho.split('/').collect();
        // user-attachments/assets/<id>, user-attachments/files/<n>/<nome> e, os antigos, <dono>/<repo>/assets|files/…
        return matches!(partes[..], ["user-attachments", "assets" | "files", _, ..] | [_, _, "assets" | "files", _, _, ..]);
    }
    url.starts_with("https://user-images.githubusercontent.com/")
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn acha_os_anexos_no_texto_da_issue() {
        let texto = "Veja ![tela](https://github.com/user-attachments/assets/0a-1b) e <img src=\"https://user-images.githubusercontent.com/1/2-a.png\">.\n\
            [log.txt](https://github.com/user-attachments/files/77/log.txt) e de novo https://github.com/user-attachments/assets/0a-1b\n\
            Não são: https://github.com/loja/app/pull/3 https://github.com/loja/app/blob/main/assets/x.png https://exemplo.com/a.png https://github.com.mau.com/user-attachments/assets/1";
        let lista = links_de_anexos(texto);
        assert_eq!(lista.iter().map(|a| a.nome.as_str()).collect::<Vec<_>>(), ["anexo-1", "2-a.png", "log.txt"]);
        assert!(no_github(&lista[0].url) && !no_github(&lista[1].url), "o login só vai para o github.com");
        assert_eq!(links_de_anexos("https://github.com/loja/app/files/9/erro.log)")[0].nome, "erro.log");
    }
}
