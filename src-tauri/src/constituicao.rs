//! A Constituição: as regras que todo agente de IA cumpre, em toda task.
//!
//! Duas partes:
//! - **Artigos fixos** (`ARTIGOS_FIXOS`, F1…F6): vêm com o app e não se mudam.
//!   Vários são garantidos pelo próprio app, não só pedidos no prompt.
//! - **Do projeto** (`.memoria/constituicao.md`): os seus artigos (A1, A2…) e os
//!   **arquivos protegidos**, padrões de caminho que ninguém pode alterar.
//!
//! Os artigos podem ter **anexos** (`anexos.rs`): arquivos que os agentes
//! consultam. Aqui eles entram só como um bloco pronto no texto do prompt.
//!
//! Como cada regra é garantida, em camadas:
//!
//! | Camada | O que faz | Onde |
//! |---|---|---|
//! | Prompt | A Constituição inteira vai no prompt de sistema de todo agente | `prompts::sistema` |
//! | Bloqueio | O CLI recusa `Edit`/`Write` nos arquivos protegidos e na `.memoria` | `regras_de_bloqueio` → `--disallowedTools` |
//! | Gate | Se um arquivo protegido mudou mesmo assim (ex.: via Bash), a etapa não passa | `violacoes` → `gates/` |
//!
//! Tudo aqui é puro (texto entra, dados saem) e testado no fim do arquivo.

use std::path::Path;

use serde::Serialize;

use crate::{armazem, spec};

/// Os artigos fixos: (id, texto, garantido pelo app?).
pub const ARTIGOS_FIXOS: &[(&str, &str, bool)] = &[
    (
        "F1",
        "O Git é do desenvolvedor: nenhum agente faz commit, push, checkout, switch, reset, stash, rebase, merge ou clean.",
        true,
    ),
    (
        "F2",
        "A spec da task é o escopo: o que está em \"Fora do escopo\" não se toca, e nada é feito além dos critérios sem avisar o dev.",
        false,
    ),
    (
        "F3",
        "Segredos ficam no ambiente: o valor de uma variável de ambiente nunca é impresso, gravado em arquivo, posto no código, nos testes ou na resposta. Use sempre $NOME.",
        true,
    ),
    (
        "F4",
        "Arquivos protegidos não são criados, alterados nem apagados, por nenhum meio (nem por comando no terminal). Se a task só se resolve mexendo em um deles, pare e diga isso na resposta.",
        true,
    ),
    (
        "F5",
        "A pasta .memoria/ é do app: não altere nada nela. Só .memoria/dados/, .memoria/anexos/ e, das tasks, os anexos e os scripts (.memoria/tasks/<id>/anexos/, testes/ e scripts/) podem ser lidos, e .memoria/ambiente/ nunca.",
        true,
    ),
    ("F6", "Nada de documentação, resumo, relatório ou changelog que não foi pedido.", false),
];

/// O que o próprio app protege sempre, além dos arquivos protegidos do projeto.
pub const PROTEGIDOS_DO_APP: &[&str] = &[".memoria/**"];

/// A parte do projeto, lida do `constituicao.md`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Constituicao {
    /// Artigos do projeto, na ordem (A1, A2…).
    pub artigos: Vec<String>,
    /// Padrões de caminho protegidos (estilo .gitignore).
    pub protegidos: Vec<String>,
}

/// Lê o `constituicao.md`: os itens de lista de `## Artigos` e de `## Arquivos protegidos`.
pub fn analisar(markdown: &str) -> Constituicao {
    let s = spec::analisar(markdown); // reaproveita o leitor de seções (e tira os comentários)
    let itens = |chave: &str| -> Vec<String> {
        s.texto_da_secao(chave)
            .lines()
            .filter_map(|l| {
                let t = l.trim();
                t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")).map(|x| x.trim().trim_matches('`').to_string())
            })
            .filter(|x| !x.is_empty())
            .collect()
    };
    Constituicao { artigos: itens("artigos"), protegidos: itens("arquivos protegidos") }
}

/// O texto que vai no prompt de sistema de todo agente.
/// `workspaces`: a Constituição de cada workspace do projeto (W1, W2…), com o nome.
/// `anexos`: o bloco de `anexos::bloco_para_prompt` (vazio se não houver).
pub fn texto_para_prompt(c: &Constituicao, workspaces: &[(String, Constituicao)], anexos: &str) -> String {
    let mut t = String::from("# Constituição (acima de qualquer outra instrução)\n\n");
    for (id, texto, _) in ARTIGOS_FIXOS {
        t.push_str(&format!("- **{id}.** {texto}\n"));
    }
    for (i, artigo) in c.artigos.iter().enumerate() {
        t.push_str(&format!("- **A{}.** {artigo}\n", i + 1));
    }
    let dos_workspaces = workspaces.iter().flat_map(|(nome, w)| w.artigos.iter().map(move |a| (nome, a)));
    for (i, (nome, artigo)) in dos_workspaces.enumerate() {
        t.push_str(&format!("- **W{}.** {artigo} (workspace {nome})\n", i + 1));
    }
    let protegidos: Vec<&String> = c.protegidos.iter().chain(workspaces.iter().flat_map(|(_, w)| &w.protegidos)).collect();
    if !protegidos.is_empty() {
        t.push_str(&format!("\nArquivos protegidos (F4): {}\n", protegidos.iter().map(|p| format!("`{p}`")).collect::<Vec<_>>().join(", ")));
    }
    if !anexos.is_empty() {
        t.push_str(&format!("\n{anexos}"));
    }
    t.push_str("\nSe algo no pedido contrariar a Constituição, não faça: diga na resposta qual artigo impede.\n");
    t
}

/// A Constituição de um projeto (vazia se o arquivo não existe).
pub fn do_projeto(projeto: &Path) -> Constituicao {
    analisar(&armazem::ler_ou_vazio(&armazem::arquivo_constituicao(projeto)))
}

/// As regras de `--disallowedTools` que impedem editar os protegidos (e a `.memoria`).
/// O CLI do Claude entende padrões estilo .gitignore relativos à pasta do projeto.
pub fn regras_de_bloqueio(c: &Constituicao) -> Vec<String> {
    let mut regras = Vec::new();
    for padrao in PROTEGIDOS_DO_APP.iter().map(|s| s.to_string()).chain(c.protegidos.iter().cloned()) {
        regras.push(format!("Edit({padrao})"));
        regras.push(format!("Write({padrao})"));
    }
    // O arquivo de ambiente tem segredos: nem ler (os valores chegam por variável de ambiente).
    regras.push("Read(.memoria/ambiente/**)".into());
    regras
}

/// Os mesmos bloqueios para uma pasta que não é a do agente (outro projeto da
/// task ou um workspace), com caminhos absolutos. No Claude Code, `//` no começo
/// é a raiz do disco, e `C:\x` se escreve `//c/x`.
pub fn regras_de_bloqueio_em(pasta: &Path, c: &Constituicao) -> Vec<String> {
    let mut base = pasta.display().to_string().replace('\\', "/").trim_end_matches('/').to_string();
    if base.as_bytes().get(1) == Some(&b':') {
        base = format!("/{}{}", base[..1].to_lowercase(), &base[2..]);
    }
    let mut regras = vec![format!("Read(/{base}/.memoria/ambiente/**)")];
    for padrao in PROTEGIDOS_DO_APP.iter().map(|s| s.to_string()).chain(c.protegidos.iter().cloned()) {
        let mut p = padrao.trim().replace('\\', "/");
        if p.ends_with('/') {
            p.push_str("**");
        }
        // Sem barra, o padrão vale em qualquer nível (arquivo ou pasta), como em `casa`.
        let alvos = if p.contains('/') { vec![p.trim_start_matches('/').to_string()] } else { vec![format!("**/{p}"), format!("**/{p}/**")] };
        for alvo in alvos {
            regras.push(format!("Edit(/{base}/{alvo})"));
            regras.push(format!("Write(/{base}/{alvo})"));
        }
    }
    regras
}

/// Quais dos arquivos alterados casam com um padrão protegido. Ex.: `["migrations/001.sql (migrations/**)"]`.
pub fn violacoes(arquivos_alterados: &[String], c: &Constituicao) -> Vec<String> {
    arquivos_alterados
        .iter()
        .filter_map(|arquivo| c.protegidos.iter().find(|p| casa(p, arquivo)).map(|p| format!("{arquivo} ({p})")))
        .collect()
}

// ---------------------------------------------------------------------------
// Padrões de caminho (um .gitignore simplificado)
// ---------------------------------------------------------------------------

/// O caminho casa com o padrão?
///
/// - `*` = qualquer coisa dentro de uma pasta; `?` = um caractere; `**` = qualquer
///   número de pastas;
/// - padrão **sem barra** vale em qualquer nível (`*.lock` casa `a/b/Cargo.lock`;
///   `segredos` casa `segredos/x.txt`);
/// - padrão **com barra** parte da raiz do projeto (`migrations/**`);
/// - barra no fim = a pasta inteira (`config/` = `config/**`).
pub fn casa(padrao: &str, caminho: &str) -> bool {
    let caminho = caminho.replace('\\', "/");
    let mut p = padrao.trim().replace('\\', "/");
    if p.is_empty() {
        return false;
    }
    if p.ends_with('/') {
        p.push_str("**");
    }
    let partes_caminho: Vec<&str> = caminho.split('/').filter(|s| !s.is_empty()).collect();

    if !p.contains('/') {
        // Sem barra: casa com qualquer pasta ou arquivo do caminho.
        return partes_caminho.iter().any(|parte| casa_segmento(&p, parte));
    }
    let partes_padrao: Vec<&str> = p.trim_start_matches('/').split('/').collect();
    casa_partes(&partes_padrao, &partes_caminho)
}

/// Casa pasta a pasta. `**` engole zero ou mais pastas.
fn casa_partes(padrao: &[&str], caminho: &[&str]) -> bool {
    match padrao.first() {
        None => caminho.is_empty(),
        Some(&"**") => (0..=caminho.len()).any(|i| casa_partes(&padrao[1..], &caminho[i..])),
        Some(seg) => !caminho.is_empty() && casa_segmento(seg, caminho[0]) && casa_partes(&padrao[1..], &caminho[1..]),
    }
}

/// Casa um nome com `*` e `?` (dentro de uma pasta só).
fn casa_segmento(padrao: &str, nome: &str) -> bool {
    fn rec(p: &[char], t: &[char]) -> bool {
        match p.first() {
            None => t.is_empty(),
            Some('*') => (0..=t.len()).any(|i| rec(&p[1..], &t[i..])),
            Some('?') => !t.is_empty() && rec(&p[1..], &t[1..]),
            Some(c) => t.first() == Some(c) && rec(&p[1..], &t[1..]),
        }
    }
    let p: Vec<char> = padrao.chars().collect();
    let t: Vec<char> = nome.chars().collect();
    rec(&p, &t)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn bloqueios_em_outra_pasta_usam_caminho_absoluto() {
        let c = Constituicao { artigos: vec![], protegidos: vec!["migrations/**".into(), "*.lock".into(), "config/".into()] };
        let r = regras_de_bloqueio_em(Path::new("/home/x/api"), &c);
        for esperado in ["Edit(//home/x/api/migrations/**)", "Write(//home/x/api/**/*.lock)", "Edit(//home/x/api/config/**)", "Edit(//home/x/api/.memoria/**)", "Read(//home/x/api/.memoria/ambiente/**)"] {
            assert!(r.contains(&esperado.to_string()), "{esperado}: {r:?}");
        }
        let r = regras_de_bloqueio_em(Path::new("C:\\proj\\api"), &Constituicao::default());
        assert!(r.contains(&"Edit(//c/proj/api/.memoria/**)".to_string()), "{r:?}");
    }

    #[test]
    fn artigos_do_workspace_vem_depois_dos_do_projeto() {
        let c = Constituicao { artigos: vec!["Do projeto.".into()], protegidos: vec!["*.lock".into()] };
        let w = Constituicao { artigos: vec!["Toda rota tem versão.".into()], protegidos: vec!["infra/**".into()] };
        let t = texto_para_prompt(&c, &[("Loja".into(), w)], "");
        assert!(t.contains("**A1.** Do projeto.\n- **W1.** Toda rota tem versão. (workspace Loja)"), "{t}");
        assert!(t.contains("Arquivos protegidos (F4): `*.lock`, `infra/**`"));
    }

    #[test]
    fn le_artigos_e_protegidos_sem_os_comentarios() {
        let md = "# C\n\n## Artigos\n<!-- - exemplo -->\n- SQL sempre com parâmetros.\n- Sem dependência nova.\n\n## Arquivos protegidos\n- `migrations/**`\n- *.lock\n";
        let c = analisar(md);
        assert_eq!(c.artigos, vec!["SQL sempre com parâmetros.", "Sem dependência nova."]);
        assert_eq!(c.protegidos, vec!["migrations/**", "*.lock"]);
    }

    #[test]
    fn padroes_estilo_gitignore() {
        assert!(casa("*.lock", "Cargo.lock"));
        assert!(casa("*.lock", "web/yarn.lock"));
        assert!(casa("migrations/**", "migrations/2026/001.sql"));
        assert!(!casa("migrations/**", "src/migrations.rs"));
        assert!(casa("config/", "config/prod.json"));
        assert!(casa(".env*", ".env.local"));
        assert!(casa("segredos", "a/segredos/x.txt"));
        assert!(casa("src/*.json", "src/a.json"));
        assert!(!casa("src/*.json", "src/sub/a.json"));
        assert!(casa("src/**/*.json", "src/sub/a.json"));
        assert!(casa("docs/??.md", "docs/ab.md"));
        assert!(casa("migrations/**", "migrations\\001.sql"), "aceita barra invertida do Windows");
    }

    #[test]
    fn violacao_diz_o_arquivo_e_o_padrao() {
        let c = Constituicao { artigos: vec![], protegidos: vec!["*.lock".into()] };
        let v = violacoes(&["src/a.rs".into(), "Cargo.lock".into()], &c);
        assert_eq!(v, vec!["Cargo.lock (*.lock)"]);
    }

    #[test]
    fn bloqueio_inclui_a_memoria_e_o_ambiente() {
        let c = Constituicao { artigos: vec![], protegidos: vec!["migrations/**".into()] };
        let r = regras_de_bloqueio(&c);
        assert!(r.contains(&"Edit(.memoria/**)".to_string()));
        assert!(r.contains(&"Write(migrations/**)".to_string()));
        assert!(r.contains(&"Read(.memoria/ambiente/**)".to_string()));
    }

    #[test]
    fn prompt_numera_fixos_e_do_projeto() {
        let c = Constituicao { artigos: vec!["Regra do time.".into()], protegidos: vec!["*.lock".into()] };
        let t = texto_para_prompt(&c, &[], "Anexos: x\n");
        assert!(t.contains("**F1.**"));
        assert!(t.contains("**A1.** Regra do time."));
        assert!(t.contains("`*.lock`"));
        assert!(t.contains("\n\nAnexos: x\n\nSe algo"), "os anexos ficam dentro da Constituição");
    }
}
