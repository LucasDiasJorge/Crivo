//! Há uma release nova no GitHub? E, no Windows, baixar e abrir o instalador.
//!
//! A tela só pergunta e manda instalar: ela não informa URL nem arquivo. Tudo
//! sai daqui, da última release **publicada** do repositório do Crivo (rascunho
//! e pré-lançamento ficam de fora), e só de endereços dele.
//!
//! O que a release precisa ter (é o que já se publica):
//! - a tag `vX.Y.Z`, maior que a versão do app;
//! - `Crivo_X.Y.Z_x64-setup.exe`, o instalador;
//! - `SHA256SUMS.txt`, com o hash dele. Sem o hash conferir, nada é aberto.
//!
//! O hash garante que o arquivo chegou inteiro e é o da release. Ele não é uma
//! assinatura: quem pudesse publicar releases no repositório publicaria os dois.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::erro::Resultado;
use crate::rede;
use crate::regra;

const API: &str = "https://api.github.com/repos/LucasDiasJorge/Crivo/releases/latest";
/// Todo download tem que começar assim.
const REPOSITORIO: &str = "https://github.com/LucasDiasJorge/Crivo/";
/// A página da última release, com as novidades e os arquivos.
pub const PAGINA: &str = "https://github.com/LucasDiasJorge/Crivo/releases/latest";
const SOMAS: &str = "SHA256SUMS.txt";
/// O instalador tem uns 3 MB: isto é só para não encher o disco se algo der errado.
const MAXIMO_DE_BYTES: u64 = 100 * 1024 * 1024;

/// A versão deste app.
pub const ATUAL: &str = env!("CARGO_PKG_VERSION");

/// O cabeçalho HTTP em que PC, celular e outro PC dizem a versão deles.
pub const CABECALHO: &str = "Crivo-Versao";

/// O que interessa da resposta do GitHub.
#[derive(Deserialize)]
pub struct Release {
    tag_name: String,
    #[serde(default)]
    assets: Vec<Arquivo>,
}

#[derive(Deserialize)]
struct Arquivo {
    name: String,
    browser_download_url: String,
}

/// O que a tela mostra no aviso.
#[derive(Serialize, Debug, PartialEq)]
pub struct NovaVersao {
    pub versao: String,
    /// Dá para instalar por aqui? Senão (outro sistema, ou release sem o
    /// instalador), o botão leva à página.
    pub instala: bool,
}

/// "v1.2.3" → [1, 2, 3]. `None` para o que não for três números.
fn numeros(versao: &str) -> Option<[u64; 3]> {
    let partes: Vec<&str> = versao.strip_prefix('v').unwrap_or(versao).split('.').collect();
    match partes[..] {
        [a, b, c] => Some([a.parse().ok()?, b.parse().ok()?, c.parse().ok()?]),
        _ => None,
    }
}

/// PC, celular e outro PC só conversam na mesma versão (2.0.1 fala com 2.0.3; com 2.1,
/// não). Antes da 2.0, nenhum dizia a sua.
pub fn conversa_com(outra: &str) -> Resultado<()> {
    let familia = |v: &str| numeros(v).map(|[maior, menor, _]| (maior, menor));
    if familia(outra) == familia(ATUAL) {
        return Ok(());
    }
    let outra = if outra.is_empty() { "1.x" } else { outra };
    Err(regra!("As versões do Crivo são diferentes ({ATUAL} e {outra}). Atualize os dois lados para a mesma."))
}

/// O instalador e o arquivo de hashes da release, se os dois existirem.
fn arquivos(release: &Release, versao: &str) -> Option<(String, String, String)> {
    let nome = format!("Crivo_{versao}_x64-setup.exe");
    let url = |procurado: &str| {
        let achado = release.assets.iter().find(|a| a.name == procurado)?;
        achado.browser_download_url.starts_with(REPOSITORIO).then(|| achado.browser_download_url.clone())
    };
    let (instalador, somas) = (url(&nome)?, url(SOMAS)?);
    Some((nome, instalador, somas))
}

/// A release é mais nova que `atual`?
pub fn comparar(release: &Release, atual: &str, windows: bool) -> Option<NovaVersao> {
    let nova = numeros(&release.tag_name)?;
    if nova <= numeros(atual)? {
        return None;
    }
    let versao = format!("{}.{}.{}", nova[0], nova[1], nova[2]);
    let instala = windows && arquivos(release, &versao).is_some();
    Some(NovaVersao { versao, instala })
}

/// O hash de `nome` no SHA256SUMS ("<hash>  <nome>" ou "<hash> *<nome>").
fn hash_de(somas: &str, nome: &str) -> Option<String> {
    somas.lines().find_map(|linha| {
        let (hash, resto) = linha.trim().split_once(char::is_whitespace)?;
        (resto.trim_start().trim_start_matches('*') == nome).then(|| hash.to_ascii_lowercase())
    })
}

/// Baixa o instalador da release para `pasta` e confere o hash. `buscar` faz o
/// download (um parâmetro para os testes não precisarem de rede).
pub fn baixar(release: &Release, atual: &str, pasta: &Path, buscar: impl Fn(&str) -> Resultado<Vec<u8>>) -> Resultado<PathBuf> {
    let nova = comparar(release, atual, true).ok_or_else(|| regra!("Não há versão nova para instalar."))?;
    let (nome, url, url_somas) = arquivos(release, &nova.versao).ok_or_else(|| regra!("Esta release não tem o instalador do Windows."))?;
    let somas = String::from_utf8_lossy(&buscar(&url_somas)?).into_owned();
    let esperado = hash_de(&somas, &nome).ok_or_else(|| regra!("A release não informa o hash do instalador. Baixe pela página dela."))?;
    let instalador = buscar(&url)?;
    let obtido: String = Sha256::digest(&instalador).iter().map(|b| format!("{b:02x}")).collect();
    if obtido != esperado {
        return Err(regra!("O instalador baixado não confere com o hash da release. Nada foi aberto."));
    }
    std::fs::create_dir_all(pasta)?;
    let destino = pasta.join(nome);
    std::fs::write(&destino, instalador)?;
    Ok(destino)
}

fn pedir(url: &str) -> Resultado<ureq::Response> {
    rede::agente()
        .get(url)
        // O GitHub recusa pedidos sem User-Agent.
        .set("User-Agent", "Crivo")
        .timeout(Duration::from_secs(120))
        .call()
        .map_err(|e| regra!("Não alcancei o GitHub: {e}"))
}

/// Baixa um arquivo da release.
pub fn buscar(url: &str) -> Resultado<Vec<u8>> {
    let mut dados = Vec::new();
    pedir(url)?.into_reader().take(MAXIMO_DE_BYTES).read_to_end(&mut dados)?;
    Ok(dados)
}

/// A última release publicada.
pub fn ultima() -> Resultado<Release> {
    pedir(API)?.into_json().map_err(|e| regra!("Resposta inválida do GitHub: {e}"))
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Como a resposta do GitHub, com o instalador de `versao`.
    fn release(versao: &str) -> Release {
        let base = format!("{REPOSITORIO}releases/download/v{versao}/");
        let arquivo = |nome: String| Arquivo { browser_download_url: format!("{base}{nome}"), name: nome };
        Release {
            tag_name: format!("v{versao}"),
            assets: vec![arquivo(format!("Crivo_{versao}_x64-setup.exe")), arquivo(SOMAS.to_string())],
        }
    }

    /// Um "download" de mentira: o hash é o de "abc".
    fn falso(url: &str) -> Resultado<Vec<u8>> {
        Ok(if url.ends_with(SOMAS) {
            b"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  Crivo_1.0.3_x64-setup.exe\n".to_vec()
        } else {
            b"abc".to_vec()
        })
    }

    #[test]
    fn so_avisa_se_for_mais_nova() {
        assert_eq!(comparar(&release("1.0.2"), "1.0.2", true), None);
        assert_eq!(comparar(&release("1.0.1"), "1.0.2", true), None);
        assert!(comparar(&release("1.0.10"), "1.0.9", true).is_some());
        assert!(comparar(&release("2.0.0"), "1.9.9", true).is_some());
    }

    #[test]
    fn so_conversa_com_a_mesma_versao_menos_a_correcao() {
        let [maior, menor, correcao] = numeros(ATUAL).unwrap();
        assert!(conversa_com(&format!("{maior}.{menor}.{}", correcao + 1)).is_ok());
        for outra in [format!("{maior}.{}.0", menor + 1), format!("{}.{menor}.0", maior + 1), "1.x".into(), String::new()] {
            assert!(conversa_com(&outra).unwrap_err().to_string().contains("Atualize os dois lados"), "{outra}");
        }
    }

    #[test]
    fn fora_do_windows_ou_sem_instalador_so_leva_a_pagina() {
        assert!(comparar(&release("1.0.3"), "1.0.2", true).unwrap().instala);
        assert!(!comparar(&release("1.0.3"), "1.0.2", false).unwrap().instala);
        let mut sem_somas = release("1.0.3");
        sem_somas.assets.pop();
        assert!(!comparar(&sem_somas, "1.0.2", true).unwrap().instala);
    }

    #[test]
    fn ignora_tag_estranha_e_endereco_de_fora() {
        let mut estranha = release("1.0.3");
        estranha.tag_name = "nightly".into();
        assert_eq!(comparar(&estranha, "1.0.2", true), None);
        let mut de_fora = release("1.0.3");
        de_fora.assets[0].browser_download_url = "https://exemplo.invalid/Crivo_1.0.3_x64-setup.exe".into();
        assert!(!comparar(&de_fora, "1.0.2", true).unwrap().instala);
    }

    #[test]
    fn aceita_os_enderecos_como_o_github_manda() {
        // Escrito por extenso, sem a constante: o nome do repositório tem C maiúsculo.
        let json = r#"{"tag_name":"v1.0.2","assets":[
            {"name":"Crivo_1.0.2_x64-setup.exe","browser_download_url":"https://github.com/LucasDiasJorge/Crivo/releases/download/v1.0.2/Crivo_1.0.2_x64-setup.exe"},
            {"name":"SHA256SUMS.txt","browser_download_url":"https://github.com/LucasDiasJorge/Crivo/releases/download/v1.0.2/SHA256SUMS.txt"}]}"#;
        let release: Release = serde_json::from_str(json).unwrap();
        assert!(comparar(&release, "1.0.1", true).unwrap().instala);
        // O SHA256SUMS publicado usa "*nome".
        assert_eq!(hash_de("95c8 *Crivo_1.0.2_x64-setup.exe\n", "Crivo_1.0.2_x64-setup.exe").as_deref(), Some("95c8"));
    }

    #[test]
    fn baixa_so_se_o_hash_conferir() {
        let pasta = std::env::temp_dir().join(format!("crivo-atualizacao-teste-{}", std::process::id()));
        let destino = baixar(&release("1.0.3"), "1.0.2", &pasta, falso).unwrap();
        assert_eq!(std::fs::read(&destino).unwrap(), b"abc");
        std::fs::remove_dir_all(&pasta).unwrap();

        let trocado = |url: &str| if url.ends_with(SOMAS) { falso(url) } else { Ok(b"outra coisa".to_vec()) };
        assert!(baixar(&release("1.0.3"), "1.0.2", &pasta, trocado).is_err());
        assert!(!pasta.exists());
    }

    #[test]
    #[ignore = "usa a rede: a última release de verdade"]
    fn verifica_a_release_de_verdade() {
        let release = ultima().unwrap();
        let pasta = std::env::temp_dir().join(format!("crivo-atualizacao-real-{}", std::process::id()));
        let destino = baixar(&release, "0.0.0", &pasta, buscar).unwrap();
        assert!(std::fs::metadata(&destino).unwrap().len() > 1_000_000);
        std::fs::remove_dir_all(&pasta).unwrap();
    }
}
