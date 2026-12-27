//! A cópia de segurança da `.memoria`, que fica fora do Git e só existe neste disco.
//!
//! Um `.zip` por cópia, na pasta que você escolher (um pendrive, o OneDrive):
//! `<pasta>/<projeto>-<código>/memoria-20261227-101500.zip`.
//!
//! - Os valores do ambiente (`.memoria/ambiente/`) **não vão**: são senhas, e a pasta
//!   pode estar na nuvem.
//! - Sozinha, uma vez por dia, ao abrir o projeto; ou quando você clica.
//! - Ficam as `GUARDA` mais novas. Só saem arquivos com o nome que o app dá.
//! - Restaurar copia antes a `.memoria` de agora, e só escreve por cima: o que foi
//!   criado depois da cópia continua.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;

use crate::armazem;
use crate::erro::Resultado;
use crate::multiprojeto::normalizar;
use crate::regra;
use crate::workspace;

const GUARDA: usize = 15;
const UM_DIA: Duration = Duration::from_secs(24 * 60 * 60);
const FORMATO: &str = "%Y%m%d-%H%M%S";

/// O que não vai para a cópia: os segredos.
const FORA: &str = "ambiente";

/// A sua escolha (vale para todos os projetos; fica na pasta de dados do app).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct ConfigCopia {
    /// Onde as cópias ficam. Vazio = desligado.
    pub pasta: String,
    /// Uma por dia, ao abrir o projeto.
    pub automatica: bool,
}

impl Default for ConfigCopia {
    fn default() -> Self {
        Self { pasta: String::new(), automatica: true }
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct CopiaFeita {
    pub arquivo: String,
    /// RFC 3339, do nome do arquivo.
    pub em: String,
    pub bytes: u64,
}

#[derive(Serialize, Clone, Debug)]
pub struct VisaoCopias {
    pub config: ConfigCopia,
    /// As deste projeto, da mais nova para a mais antiga.
    pub copias: Vec<CopiaFeita>,
}

fn arquivo_config(dir_app: &Path) -> PathBuf {
    dir_app.join("copia-da-memoria.json")
}

pub fn ler_config(dir_app: &Path) -> ConfigCopia {
    serde_json::from_str(&armazem::ler_ou_vazio(&arquivo_config(dir_app))).unwrap_or_default()
}

pub fn gravar_config(dir_app: &Path, c: &ConfigCopia) -> Resultado<()> {
    if !c.pasta.trim().is_empty() && !Path::new(c.pasta.trim()).is_dir() {
        return Err(regra!("A pasta das cópias não existe: {}", c.pasta));
    }
    armazem::gravar(&arquivo_config(dir_app), &serde_json::to_string_pretty(c)?)
}

pub fn visao(dir_app: &Path, projeto: &Path) -> VisaoCopias {
    let config = ler_config(dir_app);
    let copias = pasta_do_projeto(&config, projeto).map(|p| listar(&p)).unwrap_or_default();
    VisaoCopias { config, copias }
}

/// Dois projetos podem ter o mesmo nome: o código sai do caminho.
fn pasta_do_projeto(config: &ConfigCopia, projeto: &Path) -> Resultado<PathBuf> {
    let pasta = config.pasta.trim();
    if pasta.is_empty() {
        return Err(regra!("Escolha a pasta das cópias primeiro."));
    }
    let resumo = Sha256::digest(normalizar(projeto).as_bytes());
    let codigo: String = resumo.iter().take(3).map(|b| format!("{b:02x}")).collect();
    Ok(Path::new(pasta).join(format!("{}-{codigo}", armazem::slug(&workspace::nome(projeto)))))
}

/// A data, se o arquivo tem o nome que o app dá.
fn data_de(nome: &str) -> Option<chrono::NaiveDateTime> {
    let meio = nome.strip_prefix("memoria-")?.strip_suffix(".zip")?;
    chrono::NaiveDateTime::parse_from_str(meio, FORMATO).ok()
}

fn listar(pasta: &Path) -> Vec<CopiaFeita> {
    let entradas = fs::read_dir(pasta).into_iter().flatten().flatten();
    let mut copias: Vec<CopiaFeita> = entradas
        .filter_map(|e| {
            let nome = e.file_name().to_str()?.to_string();
            let em = data_de(&nome)?.and_local_timezone(chrono::Local).earliest()?.to_rfc3339();
            Some(CopiaFeita { arquivo: nome, em, bytes: e.metadata().map(|m| m.len()).unwrap_or(0) })
        })
        .collect();
    copias.sort_by(|a, b| b.arquivo.cmp(&a.arquivo));
    copias
}

/// Faz uma cópia agora e tira as antigas demais. Devolve o arquivo criado.
pub fn copiar(dir_app: &Path, projeto: &Path) -> Resultado<PathBuf> {
    let memoria = armazem::pasta_memoria(projeto);
    if !memoria.is_dir() {
        return Err(regra!("Este projeto ainda não tem uma `.memoria`."));
    }
    let config = ler_config(dir_app);
    let pasta = pasta_do_projeto(&config, projeto)?;
    // Sem criar a raiz: um pendrive fora do lugar viraria uma pasta no disco.
    if !Path::new(config.pasta.trim()).is_dir() {
        return Err(regra!("A pasta das cópias não existe: {}", config.pasta));
    }
    if pasta.starts_with(&memoria) {
        return Err(regra!("A pasta das cópias não pode ficar dentro da `.memoria`."));
    }
    fs::create_dir_all(&pasta)?;
    let destino = pasta.join(format!("memoria-{}.zip", chrono::Local::now().format(FORMATO)));
    let parcial = destino.with_extension("tmp");
    if let Err(e) = compactar(&memoria, &parcial).and_then(|()| Ok(fs::rename(&parcial, &destino)?)) {
        let _ = fs::remove_file(&parcial);
        return Err(regra!("Não consegui fazer a cópia: {e}"));
    }
    for velha in listar(&pasta).iter().skip(GUARDA) {
        let _ = fs::remove_file(pasta.join(&velha.arquivo));
    }
    Ok(destino)
}

/// A cópia do dia, se estiver ligada e a última já tiver mais de um dia.
pub fn copiar_se_for_a_hora(dir_app: &Path, projeto: &Path) -> Resultado<bool> {
    let config = ler_config(dir_app);
    if !config.automatica || config.pasta.trim().is_empty() || !armazem::pasta_memoria(projeto).is_dir() {
        return Ok(false);
    }
    let agora = chrono::Local::now().naive_local();
    let ultima = listar(&pasta_do_projeto(&config, projeto)?).first().and_then(|c| data_de(&c.arquivo));
    let recente = ultima.is_some_and(|u| (agora - u).to_std().map_or(true, |d| d < UM_DIA));
    if recente {
        return Ok(false);
    }
    copiar(dir_app, projeto).map(|_| true)
}

fn compactar(memoria: &Path, destino: &Path) -> Resultado<()> {
    let mut zip = zip::ZipWriter::new(fs::File::create(destino)?);
    let opcoes = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(true);
    let mut pastas = vec![memoria.to_path_buf()];
    while let Some(pasta) = pastas.pop() {
        for e in fs::read_dir(&pasta)? {
            let e = e?;
            let (caminho, tipo) = (e.path(), e.file_type()?);
            let relativo = caminho.strip_prefix(memoria).unwrap_or(&caminho).to_string_lossy().replace('\\', "/");
            // Um atalho levaria para fora da `.memoria`: não é seguido.
            if relativo == FORA || tipo.is_symlink() {
                continue;
            }
            if tipo.is_dir() {
                pastas.push(caminho);
            } else if tipo.is_file() {
                zip.start_file(relativo, opcoes).map_err(|e| regra!("{e}"))?;
                std::io::copy(&mut fs::File::open(&caminho)?, &mut zip)?;
            }
        }
    }
    zip.finish().map_err(|e| regra!("{e}"))?.flush()?;
    Ok(())
}

/// Volta uma cópia por cima da `.memoria`. A de agora é copiada antes.
pub fn restaurar(dir_app: &Path, projeto: &Path, arquivo: &str) -> Resultado<usize> {
    let pasta = pasta_do_projeto(&ler_config(dir_app), projeto)?;
    // Só um dos arquivos da lista: o nome vem da tela.
    if !listar(&pasta).iter().any(|c| c.arquivo == arquivo) {
        return Err(regra!("Esta cópia não está mais na pasta: {arquivo}"));
    }
    // Lida inteira antes de tudo: um arquivo estragado não deixa nada pela metade.
    let mut conteudo = Vec::new();
    let mut zip = zip::ZipArchive::new(fs::File::open(pasta.join(arquivo))?).map_err(|e| regra!("A cópia está estragada: {e}"))?;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| regra!("A cópia está estragada: {e}"))?;
        let Some(caminho) = f.enclosed_name() else { return Err(regra!("A cópia tem um caminho que sai da pasta: {}", f.name())) };
        if f.is_dir() || caminho.starts_with(FORA) {
            continue;
        }
        let mut bytes = Vec::new();
        f.read_to_end(&mut bytes).map_err(|e| regra!("A cópia está estragada: {e}"))?;
        conteudo.push((caminho, bytes));
    }
    let memoria = armazem::pasta_memoria(projeto);
    if memoria.is_dir() {
        copiar(dir_app, projeto)?;
    } else {
        fs::create_dir_all(&memoria)?;
    }
    for (caminho, bytes) in &conteudo {
        armazem::gravar_bytes(&memoria.join(caminho), bytes)?;
    }
    Ok(conteudo.len())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn copia_sem_os_segredos_e_restaura_por_cima() {
        let raiz = std::env::temp_dir().join(format!("crivo-seguranca-{}", std::process::id()));
        let _ = fs::remove_dir_all(&raiz);
        let (app, projeto, copias) = (raiz.join("app"), raiz.join("loja"), raiz.join("copias"));
        for p in [&app, &copias, &projeto.join(".memoria/ambiente"), &projeto.join(".memoria/tasks/001-x")] {
            fs::create_dir_all(p).unwrap();
        }
        let spec = projeto.join(".memoria/tasks/001-x/spec.md");
        fs::write(&spec, "antes").unwrap();
        fs::write(projeto.join(".memoria/ambiente/comum.env"), "SENHA=x").unwrap();

        assert!(copiar(&app, &projeto).is_err(), "sem pasta escolhida");
        gravar_config(&app, &ConfigCopia { pasta: copias.display().to_string(), automatica: true }).unwrap();
        assert!(copiar_se_for_a_hora(&app, &projeto).unwrap());
        assert!(!copiar_se_for_a_hora(&app, &projeto).unwrap(), "uma por dia");

        let feita = visao(&app, &projeto).copias[0].arquivo.clone();
        let caminho = pasta_do_projeto(&ler_config(&app), &projeto).unwrap().join(&feita);
        let zip = zip::ZipArchive::new(fs::File::open(&caminho).unwrap()).unwrap();
        assert!(zip.file_names().all(|n| !n.starts_with("ambiente")), "os segredos ficam de fora");
        // Com outra data, para a cópia que o restaurar faz não ter o mesmo nome.
        let antiga = "memoria-20200101-000000.zip";
        fs::rename(&caminho, caminho.with_file_name(antiga)).unwrap();

        fs::write(&spec, "depois").unwrap();
        fs::write(projeto.join(".memoria/novo.md"), "novo").unwrap();
        restaurar(&app, &projeto, antiga).unwrap();
        assert_eq!(fs::read_to_string(&spec).unwrap(), "antes");
        assert!(projeto.join(".memoria/novo.md").is_file(), "o que veio depois fica");
        assert!(projeto.join(".memoria/ambiente/comum.env").is_file());
        assert_eq!(visao(&app, &projeto).copias.len(), 2, "a de agora foi guardada antes");
        assert!(restaurar(&app, &projeto, "../../x.zip").is_err());
        let _ = fs::remove_dir_all(&raiz);
    }

    #[test]
    fn guarda_so_as_mais_novas_e_nao_toca_no_que_nao_e_dela() {
        let raiz = std::env::temp_dir().join(format!("crivo-seguranca2-{}", std::process::id()));
        let _ = fs::remove_dir_all(&raiz);
        let projeto = raiz.join("loja");
        fs::create_dir_all(projeto.join(".memoria")).unwrap();
        gravar_config(&raiz, &ConfigCopia { pasta: raiz.display().to_string(), automatica: true }).unwrap();
        let pasta = pasta_do_projeto(&ler_config(&raiz), &projeto).unwrap();
        fs::create_dir_all(&pasta).unwrap();
        for dia in 1..=20 {
            fs::write(pasta.join(format!("memoria-202001{dia:02}-000000.zip")), "").unwrap();
        }
        fs::write(pasta.join("meu.zip"), "").unwrap();
        copiar(&raiz, &projeto).unwrap();
        let ficou = listar(&pasta);
        assert_eq!(ficou.len(), GUARDA);
        assert!(!pasta.join("memoria-20200101-000000.zip").exists() && pasta.join("meu.zip").exists());
        let _ = fs::remove_dir_all(&raiz);
    }
}
