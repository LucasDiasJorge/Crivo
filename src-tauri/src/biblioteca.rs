//! A biblioteca de conceitos: o que você estuda (em livros, cursos) escrito como
//! instrução curta, para os funcionários aplicarem.
//!
//! É **pessoal e vale para todos os projetos**: fica na pasta de dados do app,
//! não na `.memoria` de um projeto.
//!
//! ```text
//! %APPDATA%\dev.crivo\biblioteca\
//!   tdd.md            # TDD: vermelho, verde, refatorar
//!   aaa.md            Fonte: Kent Beck…
//!                     - texto do conceito
//! ```
//!
//! Cada projeto escolhe, por funcionário, quais conceitos ele aplica (os ids, em
//! `projeto.json` › `equipe` › `conceitos`). O texto dos escolhidos vai no prompt
//! de sistema daquele funcionário, então seja breve: tudo é lido em toda execução.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::armazem;
use crate::erro::Resultado;
use crate::regra;

/// Um conceito. O `id` é o nome do arquivo (sem `.md`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Conceito {
    pub id: String,
    pub titulo: String,
    /// De onde veio (livro, autor). Ajuda você a lembrar e a IA a situar.
    pub fonte: String,
    pub texto: String,
}

/// Exemplos para começar (escritos para o app, com as ideias de cada fonte).
const EXEMPLOS: &[(&str, &str)] = &[
    ("tdd", include_str!("../modelos/conceitos/tdd.md")),
    ("aaa", include_str!("../modelos/conceitos/aaa.md")),
    ("valores-limite", include_str!("../modelos/conceitos/valores-limite.md")),
    ("caracterizacao", include_str!("../modelos/conceitos/caracterizacao.md")),
    ("revisao-risco", include_str!("../modelos/conceitos/revisao-risco.md")),
];

pub fn pasta(dir_app: &Path) -> PathBuf {
    dir_app.join("biblioteca")
}

/// Id: letras minúsculas, números e hífen (vira nome de arquivo).
fn validar_id(id: &str) -> Resultado<()> {
    let ok = !id.is_empty() && id.len() <= 60 && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if ok {
        Ok(())
    } else {
        Err(regra!("Id de conceito inválido: {id}"))
    }
}

/// Lê o Markdown: `# Título`, uma linha `Fonte: …` (opcional) e o resto é o texto.
pub fn analisar(id: &str, md: &str) -> Conceito {
    let mut c = Conceito { id: id.to_string(), ..Default::default() };
    let mut corpo = Vec::new();
    for linha in md.lines() {
        if c.titulo.is_empty() {
            if let Some(t) = linha.strip_prefix("# ") {
                c.titulo = t.trim().to_string();
                continue;
            }
        }
        if c.fonte.is_empty() && corpo.iter().all(|l: &&str| l.trim().is_empty()) {
            if let Some(f) = linha.trim().strip_prefix("Fonte:") {
                c.fonte = f.trim().to_string();
                continue;
            }
        }
        corpo.push(linha);
    }
    c.texto = corpo.join("\n").trim().to_string();
    if c.titulo.is_empty() {
        c.titulo = id.to_string();
    }
    c
}

/// O inverso de `analisar`.
pub fn formatar(c: &Conceito) -> String {
    let mut s = format!("# {}\n\n", c.titulo.trim());
    if !c.fonte.trim().is_empty() {
        s.push_str(&format!("Fonte: {}\n\n", c.fonte.trim()));
    }
    s.push_str(c.texto.trim());
    s.push('\n');
    s
}

/// Todos os conceitos da biblioteca, por título.
pub fn listar(dir_app: &Path) -> Vec<Conceito> {
    let Ok(entradas) = std::fs::read_dir(pasta(dir_app)) else { return Vec::new() };
    let mut lista: Vec<Conceito> = entradas
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let nome = e.file_name().to_string_lossy().to_string();
            let id = nome.strip_suffix(".md")?.to_string();
            validar_id(&id).ok()?;
            Some(analisar(&id, &std::fs::read_to_string(e.path()).ok()?))
        })
        .collect();
    lista.sort_by_key(|c| c.titulo.to_lowercase());
    lista
}

/// Os conceitos com esses ids, na ordem pedida, e os ids que não existem mais.
pub fn buscar(dir_app: &Path, ids: &[String]) -> (Vec<Conceito>, Vec<String>) {
    let todos = listar(dir_app);
    let mut achados = Vec::new();
    let mut faltando = Vec::new();
    for id in ids {
        match todos.iter().find(|c| &c.id == id) {
            Some(c) => achados.push(c.clone()),
            None => faltando.push(id.clone()),
        }
    }
    (achados, faltando)
}

/// Cria (id vazio → gerado do título) ou atualiza um conceito.
pub fn salvar(dir_app: &Path, mut c: Conceito) -> Resultado<Conceito> {
    if c.titulo.trim().is_empty() || c.texto.trim().is_empty() {
        return Err(regra!("Dê um título e escreva o conceito."));
    }
    if c.id.is_empty() {
        let base = armazem::slug(&c.titulo);
        let mut id = base.clone();
        let mut n = 2;
        while pasta(dir_app).join(format!("{id}.md")).exists() {
            id = format!("{base}-{n}");
            n += 1;
        }
        c.id = id;
    }
    validar_id(&c.id)?;
    armazem::gravar(&pasta(dir_app).join(format!("{}.md", c.id)), &formatar(&c))?;
    Ok(c)
}

pub fn apagar(dir_app: &Path, id: &str) -> Resultado<()> {
    validar_id(id)?;
    let caminho = pasta(dir_app).join(format!("{id}.md"));
    if caminho.exists() {
        std::fs::remove_file(caminho)?;
    }
    Ok(())
}

pub fn exemplos() -> Vec<Conceito> {
    EXEMPLOS.iter().map(|(id, md)| analisar(id, md)).collect()
}

/// Copia um exemplo para a biblioteca (sem sobrescrever um que você já editou).
pub fn adicionar_exemplo(dir_app: &Path, id: &str) -> Resultado<Conceito> {
    let c = exemplos().into_iter().find(|c| c.id == id).ok_or_else(|| regra!("Exemplo {id} não existe."))?;
    let caminho = pasta(dir_app).join(format!("{id}.md"));
    if caminho.exists() {
        return Err(regra!("Já há um conceito \"{id}\" na sua biblioteca."));
    }
    armazem::gravar(&caminho, &formatar(&c))?;
    Ok(c)
}

/// O bloco do prompt de sistema com os conceitos do funcionário.
pub fn texto_para_prompt(conceitos: &[Conceito]) -> String {
    if conceitos.is_empty() {
        return String::new();
    }
    let mut t = String::from("# Conceitos que você aplica\n\nPrincípios que o dev estudou e quer ver no seu trabalho. Aplique-os junto com a sua skill.\n");
    for c in conceitos {
        let fonte = if c.fonte.is_empty() { String::new() } else { format!(" ({})", c.fonte) };
        t.push_str(&format!("\n## {}{fonte}\n\n{}\n", c.titulo, c.texto.trim()));
    }
    t
}

/// Estimativa grosseira de tokens (~4 caracteres por token, em português).
pub fn estimar_tokens(texto: &str) -> usize {
    texto.chars().count().div_ceil(4)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_titulo_fonte_e_texto() {
        let c = analisar("tdd", "# TDD\n\nFonte: Kent Beck\n\n- teste antes\n- passo pequeno\n");
        assert_eq!(c.titulo, "TDD");
        assert_eq!(c.fonte, "Kent Beck");
        assert_eq!(c.texto, "- teste antes\n- passo pequeno");
        assert_eq!(analisar("tdd", &formatar(&c)), c, "formatar e analisar são inversos");
    }

    #[test]
    fn todo_exemplo_tem_titulo_fonte_e_texto() {
        for c in exemplos() {
            assert!(!c.titulo.is_empty() && !c.fonte.is_empty() && !c.texto.is_empty(), "{}", c.id);
            assert!(estimar_tokens(&c.texto) < 250, "exemplo {} longo demais para ir em todo prompt", c.id);
        }
    }

    #[test]
    fn salvar_gera_id_unico_e_buscar_acusa_o_que_falta() {
        let dir = std::env::temp_dir().join(format!("tfl-biblioteca-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let a = salvar(&dir, Conceito { titulo: "Clean Code".into(), texto: "funções pequenas".into(), ..Default::default() }).unwrap();
        let b = salvar(&dir, Conceito { titulo: "Clean Code".into(), texto: "nomes bons".into(), ..Default::default() }).unwrap();
        assert_eq!(a.id, "clean-code");
        assert_eq!(b.id, "clean-code-2");
        let (achados, faltando) = buscar(&dir, &["clean-code-2".into(), "sumiu".into()]);
        assert_eq!(achados[0].texto, "nomes bons");
        assert_eq!(faltando, vec!["sumiu"]);
        assert!(adicionar_exemplo(&dir, "tdd").is_ok());
        assert!(adicionar_exemplo(&dir, "tdd").is_err(), "não sobrescreve");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn prompt_traz_titulo_fonte_e_texto() {
        let t = texto_para_prompt(&exemplos()[..1]);
        assert!(t.contains("## TDD: vermelho, verde, refatorar (Kent Beck"));
        assert!(texto_para_prompt(&[]).is_empty());
    }
}
