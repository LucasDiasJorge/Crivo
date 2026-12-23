//! Os anexos da Constituição: arquivos que dão contexto aos artigos (o padrão de
//! API do time, o guia de estilo, um contrato em PDF, um diagrama).
//!
//! ```text
//! .memoria/
//!   anexos/<arquivo>     as cópias dos arquivos anexados
//!   anexos.json          quando consultar cada um: {"padrao-api.pdf": "ao mexer em endpoints"}
//! ```
//!
//! O **conteúdo não vai no prompt**: a Constituição entra em toda execução de todo
//! funcionário, e um PDF ali custaria tokens sempre. Vai a lista (o caminho e
//! quando consultar), e o funcionário lê com a ferramenta `Read` o que tiver a ver
//! com a task. É o mesmo jeito dos dados de teste (`ambiente.rs`).
//!
//! Por isso só entram arquivos que os funcionários conseguem ler: texto, PDF e
//! imagem. A pasta é a fonte da verdade: descrição sem arquivo é ignorada.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use base64::Engine;
use serde::Serialize;

use crate::armazem::{self, PASTA_MEMORIA};
use crate::erro::Resultado;
use crate::regra;

/// A lista vai em todo prompt: um limite evita que ela cresça sem ninguém notar.
pub const MAXIMO_DE_ANEXOS: usize = 20;
/// Espelho em `src/telas/constituicao.ts` (a tela recusa antes de enviar).
pub const MAXIMO_DE_BYTES: usize = 10 * 1024 * 1024;
const MAXIMO_DA_DESCRICAO: usize = 200;

/// Formatos binários que a ferramenta `Read` entende. O resto precisa ser texto.
const BINARIOS_LEGIVEIS: &[&str] = &["pdf", "png", "jpg", "jpeg", "gif", "webp"];

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Anexo {
    pub nome: String,
    /// Relativo ao projeto, com `/` (ex.: `.memoria/anexos/padrao-api.pdf`).
    pub caminho: String,
    pub bytes: u64,
    /// Quando consultar (vai no prompt). Vazio = só o caminho.
    pub descricao: String,
}

fn pasta(projeto: &Path) -> PathBuf {
    armazem::pasta_memoria(projeto).join("anexos")
}

fn arquivo_descricoes(projeto: &Path) -> PathBuf {
    armazem::pasta_memoria(projeto).join("anexos.json")
}

fn ler_descricoes(projeto: &Path) -> BTreeMap<String, String> {
    serde_json::from_str(&armazem::ler_ou_vazio(&arquivo_descricoes(projeto))).unwrap_or_default()
}

fn gravar_descricoes(projeto: &Path, descricoes: &BTreeMap<String, String>) -> Resultado<()> {
    armazem::gravar(&arquivo_descricoes(projeto), &serde_json::to_string_pretty(descricoes)?)
}

/// O nome vem do front: só um nome de arquivo simples, nunca um caminho. Também
/// recusa o que o Windows não aceita e o que quebraria a linha do prompt.
fn validar_nome(nome: &str) -> Resultado<()> {
    let proibido = |c: char| c.is_control() || "/\\:*?\"<>|`".contains(c);
    if nome.trim().is_empty() || nome.chars().count() > 120 || nome.contains("..") || nome.ends_with(['.', ' ']) || nome.chars().any(proibido) {
        return Err(regra!("Nome de anexo inválido: {nome}"));
    }
    Ok(())
}

/// Os anexos do projeto, em ordem alfabética.
pub fn listar(projeto: &Path) -> Vec<Anexo> {
    let Ok(entradas) = std::fs::read_dir(pasta(projeto)) else { return Vec::new() };
    let descricoes = ler_descricoes(projeto);
    let mut lista: Vec<Anexo> = entradas
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let meta = e.metadata().ok().filter(|m| m.is_file())?;
            let nome = e.file_name().into_string().ok().filter(|n| validar_nome(n).is_ok())?;
            Some(Anexo {
                caminho: format!("{PASTA_MEMORIA}/anexos/{nome}"),
                bytes: meta.len(),
                descricao: descricoes.get(&nome).cloned().unwrap_or_default(),
                nome,
            })
        })
        .collect();
    lista.sort_by(|a, b| a.nome.cmp(&b.nome));
    lista
}

/// Guarda uma cópia do arquivo. `conteudo` vem em base64 (a tela o lê e envia, o
/// que também funciona controlando outro PC). Mesmo nome = substitui, e a
/// descrição continua.
pub fn anexar(projeto: &Path, nome: &str, conteudo: &str) -> Resultado<()> {
    validar_nome(nome)?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(conteudo).map_err(|_| regra!("O arquivo {nome} chegou incompleto. Tente de novo."))?;
    if bytes.is_empty() {
        return Err(regra!("O arquivo {nome} está vazio."));
    }
    if bytes.len() > MAXIMO_DE_BYTES {
        return Err(regra!("O arquivo {nome} passa de 10 MB."));
    }
    let extensao = Path::new(nome).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    // Um byte zero não aparece em texto: é como o Git separa texto de binário.
    if !BINARIOS_LEGIVEIS.contains(&extensao.as_str()) && bytes.contains(&0) {
        return Err(regra!("Os funcionários não conseguem ler {nome}. Anexe texto, PDF ou imagem (um Word ou Excel, exporte para PDF ou CSV)."));
    }
    let destino = pasta(projeto).join(nome);
    if !destino.exists() && listar(projeto).len() >= MAXIMO_DE_ANEXOS {
        return Err(regra!("A Constituição já tem {MAXIMO_DE_ANEXOS} anexos, o máximo. Remova um antes."));
    }
    armazem::gravar_bytes(&destino, &bytes)
}

/// Diz quando consultar o anexo (vazio = tira a descrição).
pub fn descrever(projeto: &Path, nome: &str, descricao: &str) -> Resultado<()> {
    conferir_que_existe(projeto, nome)?;
    // Uma linha só: vira um item de lista no prompt.
    let descricao: String = descricao.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MAXIMO_DA_DESCRICAO).collect();
    let mut descricoes = ler_descricoes(projeto);
    if descricao.is_empty() {
        descricoes.remove(nome);
    } else {
        descricoes.insert(nome.to_string(), descricao);
    }
    gravar_descricoes(projeto, &descricoes)
}

/// Apaga a cópia (o arquivo original, fora da `.memoria`, não é tocado).
pub fn remover(projeto: &Path, nome: &str) -> Resultado<()> {
    conferir_que_existe(projeto, nome)?;
    std::fs::remove_file(pasta(projeto).join(nome))?;
    let mut descricoes = ler_descricoes(projeto);
    if descricoes.remove(nome).is_some() {
        gravar_descricoes(projeto, &descricoes)?;
    }
    Ok(())
}

fn conferir_que_existe(projeto: &Path, nome: &str) -> Resultado<()> {
    validar_nome(nome)?;
    if !pasta(projeto).join(nome).is_file() {
        return Err(regra!("O anexo {nome} não existe mais."));
    }
    Ok(())
}

/// O bloco que entra na Constituição, no prompt de sistema (vazio sem anexos).
pub fn bloco_para_prompt(anexos: &[Anexo]) -> String {
    if anexos.is_empty() {
        return String::new();
    }
    let mut t = String::from(
        "Anexos da Constituição: explicam e detalham os artigos. Antes de trabalhar, leia os que têm a ver com o seu pedido e siga-os; em conflito, vale o artigo.\n",
    );
    for a in anexos {
        if a.descricao.is_empty() {
            t.push_str(&format!("- `{}`\n", a.caminho));
        } else {
            t.push_str(&format!("- `{}`: {}\n", a.caminho, a.descricao));
        }
    }
    t
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Um projeto numa pasta temporária, apagado no fim.
    struct Pasta(PathBuf);
    impl Pasta {
        fn nova(nome: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("crivo-anexos-{nome}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Pasta(dir)
        }
    }
    impl Drop for Pasta {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn b64(bytes: &[u8]) -> String {
        base64::engine::general_purpose::STANDARD.encode(bytes)
    }

    #[test]
    fn anexa_descreve_substitui_e_remove() {
        let p = Pasta::nova("ciclo");
        anexar(&p.0, "Padrão de API.md", &b64(b"# v1")).unwrap();
        descrever(&p.0, "Padrão de API.md", "  ao mexer\n em endpoints ").unwrap();
        anexar(&p.0, "Padrão de API.md", &b64(b"# versao 2")).unwrap();
        let lista = listar(&p.0);
        assert_eq!(lista.len(), 1);
        assert_eq!(lista[0].caminho, ".memoria/anexos/Padrão de API.md");
        assert_eq!(lista[0].bytes, 10, "o mesmo nome substitui");
        assert_eq!(lista[0].descricao, "ao mexer em endpoints", "numa linha só, e continua ao substituir");
        assert!(p.0.join(".memoria/.gitignore").exists(), "fora do Git, como toda a .memoria");

        remover(&p.0, "Padrão de API.md").unwrap();
        assert!(listar(&p.0).is_empty());
        assert!(ler_descricoes(&p.0).is_empty());
        assert!(remover(&p.0, "Padrão de API.md").is_err());
    }

    #[test]
    fn nome_nunca_sai_da_pasta() {
        let p = Pasta::nova("nome");
        for nome in ["../decisoes.md", "a/b.md", "a\\b.md", "C:x.md", "..", "", " ", "a\nb.md", "a`b.md", "a."] {
            assert!(anexar(&p.0, nome, &b64(b"x")).is_err(), "aceitou {nome:?}");
            assert!(remover(&p.0, nome).is_err(), "removeu {nome:?}");
            assert!(descrever(&p.0, nome, "x").is_err(), "descreveu {nome:?}");
        }
        anexar(&p.0, ".editorconfig", &b64(b"x")).unwrap();
    }

    #[test]
    fn so_entra_o_que_da_para_ler() {
        let p = Pasta::nova("tipos");
        let binario = b64(b"PK\x03\x04\x00\x00");
        assert!(anexar(&p.0, "contrato.docx", &binario).unwrap_err().to_string().contains("PDF"));
        anexar(&p.0, "contrato.PDF", &binario).unwrap();
        anexar(&p.0, "sem-extensao", &b64("ação".as_bytes())).unwrap();
        assert!(anexar(&p.0, "vazio.md", "").is_err());
        assert!(anexar(&p.0, "cortado.md", "abc").is_err());
        assert!(anexar(&p.0, "grande.md", &b64(&vec![b'a'; MAXIMO_DE_BYTES + 1])).is_err());
        anexar(&p.0, "no-limite.md", &b64(&vec![b'a'; MAXIMO_DE_BYTES])).unwrap();
    }

    #[test]
    fn no_maximo_deixa_substituir_mas_nao_acrescentar() {
        let p = Pasta::nova("maximo");
        for i in 0..MAXIMO_DE_ANEXOS {
            anexar(&p.0, &format!("{i}.md"), &b64(b"x")).unwrap();
        }
        assert!(anexar(&p.0, "mais-um.md", &b64(b"x")).is_err());
        anexar(&p.0, "0.md", &b64(b"novo")).unwrap();
    }

    #[test]
    fn prompt_leva_o_caminho_e_quando_ler_nunca_o_conteudo() {
        let p = Pasta::nova("prompt");
        assert_eq!(bloco_para_prompt(&listar(&p.0)), "");
        anexar(&p.0, "a.md", &b64(b"CONTEUDO")).unwrap();
        anexar(&p.0, "b.png", &b64(b"\x89PNG\x00")).unwrap();
        descrever(&p.0, "a.md", "ao mexer em endpoints").unwrap();
        let t = bloco_para_prompt(&listar(&p.0));
        assert!(t.contains("- `.memoria/anexos/a.md`: ao mexer em endpoints\n"));
        assert!(t.contains("- `.memoria/anexos/b.png`\n"));
        assert!(!t.contains("CONTEUDO"));
    }
}
