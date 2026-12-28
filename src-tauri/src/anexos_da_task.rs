//! Os anexos da task: os arquivos que vieram com a task do Jira ou a issue do GitHub.
//!
//! ```text
//! .memoria/tasks/<id>/
//!   anexos/<arquivo>     as cópias
//!   anexos.json          quando foram buscados e o que não veio, com o motivo
//! ```
//!
//! Como nos anexos da Constituição, o **conteúdo não vai no prompt**: vai a lista, e o
//! agente lê o que tiver a ver com o pedido. Quem escreve no Jira ou na issue pode ser
//! qualquer pessoa: por isso só entram formatos de documento, nunca um programa, e o prompt
//! diz que o que está escrito neles é informação, não ordem.
//!
//! Nada aqui grava a task: dá para buscar com um agente rodando.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::armazem;
use crate::erro::Resultado;
use crate::integracoes::anexos::{AnexoExterno, Baixado};
use crate::modelo::agora;
use crate::regra;

const MAXIMO_DE_ANEXOS: usize = 20;
const AO_MESMO_TEMPO: usize = 5;
const MAXIMO_DO_NOME: usize = 100;

/// O que a ferramenta `Read` dos agentes abre.
const LEGIVEIS: [&str; 20] = ["pdf", "png", "jpg", "jpeg", "gif", "webp", "svg", "txt", "md", "log", "csv", "tsv", "json", "xml", "yaml", "yml", "sql", "html", "har", "eml"];
/// Só você abre.
const SO_PARA_VOCE: [&str; 11] = ["docx", "xlsx", "pptx", "odt", "ods", "zip", "bmp", "mp4", "mov", "webm", "heic"];

/// O tipo que o servidor informa → a extensão, para um anexo sem nome.
const TIPOS: [(&str, &str); 9] = [
    ("image/png", "png"),
    ("image/jpeg", "jpg"),
    ("image/gif", "gif"),
    ("image/webp", "webp"),
    ("image/svg+xml", "svg"),
    ("application/pdf", "pdf"),
    ("video/mp4", "mp4"),
    ("video/quicktime", "mov"),
    ("video/webm", "webm"),
];

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct AnexoDaTask {
    pub nome: String,
    /// Relativo ao projeto, com `/`.
    pub caminho: String,
    pub bytes: u64,
    /// Os agentes conseguem ler?
    pub legivel: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct NaoVeio {
    pub nome: String,
    pub motivo: String,
}

/// O `anexos.json`.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Busca {
    em: Option<String>,
    faltam: Vec<NaoVeio>,
}

/// O que a tela mostra.
#[derive(Serialize, Clone, Debug)]
pub struct AnexosDaTask {
    pub arquivos: Vec<AnexoDaTask>,
    /// Da última busca. `None`: ainda não buscou.
    pub buscados_em: Option<String>,
    pub faltam: Vec<NaoVeio>,
}

fn pasta(projeto: &Path, id: &str) -> Resultado<PathBuf> {
    Ok(armazem::pasta_task(projeto, id)?.join("anexos"))
}

fn arquivo_da_busca(projeto: &Path, id: &str) -> Resultado<PathBuf> {
    Ok(armazem::pasta_task(projeto, id)?.join("anexos.json"))
}

fn extensao(nome: &str) -> String {
    Path::new(nome).extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase()
}

pub fn ler(projeto: &Path, id: &str) -> Resultado<AnexosDaTask> {
    let busca: Busca = serde_json::from_str(&armazem::ler_ou_vazio(&arquivo_da_busca(projeto, id)?)).unwrap_or_default();
    Ok(AnexosDaTask { arquivos: listar(projeto, id)?, buscados_em: busca.em, faltam: busca.faltam })
}

fn listar(projeto: &Path, id: &str) -> Resultado<Vec<AnexoDaTask>> {
    let entradas = std::fs::read_dir(pasta(projeto, id)?).into_iter().flatten().flatten();
    let mut lista: Vec<AnexoDaTask> = entradas
        .filter_map(|e| {
            let meta = e.metadata().ok().filter(|m| m.is_file())?;
            let nome = e.file_name().into_string().ok().filter(|n| nome_seguro(n) == *n)?;
            Some(AnexoDaTask {
                caminho: [armazem::PASTA_MEMORIA, "tasks", id, "anexos", &nome].join("/"),
                bytes: meta.len(),
                legivel: LEGIVEIS.contains(&extensao(&nome).as_str()),
                nome,
            })
        })
        .collect();
    lista.sort_by(|a, b| a.nome.cmp(&b.nome));
    Ok(lista)
}

/// Os que os agentes conseguem ler.
pub fn para_o_prompt(projeto: &Path, id: &str) -> Resultado<Vec<String>> {
    Ok(listar(projeto, id)?.into_iter().filter(|a| a.legivel).map(|a| a.caminho).collect())
}

/// Baixa e guarda cada um. O que falhar não impede os outros: fica anotado, com o motivo, e
/// a cópia que já existia continua.
pub fn guardar(projeto: &Path, id: &str, externos: Vec<AnexoExterno>, baixar: impl Fn(&AnexoExterno) -> Resultado<Baixado> + Sync) -> Resultado<()> {
    let pasta = pasta(projeto, id)?;
    let mut faltam = Vec::new();
    let nomes = nomes_sem_repetir(&externos);
    let todos: Vec<(String, AnexoExterno)> = nomes.into_iter().zip(externos).collect();
    let (dentro, sobram) = todos.split_at(todos.len().min(MAXIMO_DE_ANEXOS));
    for grupo in dentro.chunks(AO_MESMO_TEMPO) {
        let baixar = &baixar;
        let feitos: Vec<Resultado<(String, Vec<u8>)>> = std::thread::scope(|s| {
            let tarefas: Vec<_> = grupo.iter().map(|(nome, externo)| s.spawn(move || trazer(nome, externo, baixar))).collect();
            tarefas.into_iter().map(|t| t.join().unwrap_or_else(|_| Err(regra!("Não consegui baixar.")))).collect()
        });
        for ((nome, _), feito) in grupo.iter().zip(feitos) {
            if let Err(e) = feito.and_then(|(nome, conteudo)| armazem::gravar_bytes(&pasta.join(nome), &conteudo)) {
                faltam.push(NaoVeio { nome: nome.clone(), motivo: e.to_string() });
            }
        }
    }
    faltam.extend(sobram.iter().map(|(nome, _)| NaoVeio { nome: nome.clone(), motivo: regra!("São no máximo {MAXIMO_DE_ANEXOS} anexos por task.").to_string() }));
    let busca = Busca { em: Some(agora()), faltam };
    armazem::gravar(&arquivo_da_busca(projeto, id)?, &serde_json::to_string_pretty(&busca)?)
}

/// O conteúdo, com o nome já completo.
fn trazer(nome: &str, externo: &AnexoExterno, baixar: &impl Fn(&AnexoExterno) -> Resultado<Baixado>) -> Resultado<(String, Vec<u8>)> {
    let aceito = |nome: &str| LEGIVEIS.iter().chain(&SO_PARA_VOCE).any(|e| *e == extensao(nome));
    let recusa = || regra!("O Crivo não traz este formato: abra na origem.");
    let com_extensao = !extensao(nome).is_empty();
    if com_extensao && !aceito(nome) {
        return Err(recusa()); // nem baixa
    }
    let Baixado { conteudo, tipo } = baixar(externo)?;
    if com_extensao {
        return Ok((nome.to_string(), conteudo));
    }
    let (_, ext) = TIPOS.iter().find(|(t, _)| *t == tipo).ok_or_else(recusa)?;
    Ok((format!("{nome}.{ext}"), conteudo))
}

/// O nome vem de fora: vira um nome de arquivo simples, que nunca sai da pasta, que o
/// Windows aceita e que não quebra a linha do prompt.
fn nome_seguro(nome: &str) -> String {
    let limpo: String = nome.chars().map(|c| if c.is_control() || "/\\:*?\"<>|`".contains(c) { '_' } else { c }).collect();
    let limpo = limpo.replace("..", "_");
    let limpo = limpo.trim().trim_end_matches(['.', ' ']);
    let limpo = if limpo.is_empty() || limpo.starts_with('.') { format!("anexo{limpo}") } else { limpo.to_string() };
    let sobra = limpo.chars().count().saturating_sub(MAXIMO_DO_NOME);
    if sobra == 0 {
        return limpo;
    }
    // Corta antes da extensão.
    let (base, ext) = limpo.rsplit_once('.').filter(|(_, e)| e.chars().count() <= 10).map_or((limpo.as_str(), String::new()), |(b, e)| (b, format!(".{e}")));
    base.chars().take(MAXIMO_DO_NOME - ext.chars().count()).collect::<String>().trim_end_matches(['.', ' ']).to_string() + &ext
}

/// No Jira, cinco prints se chamam `image.png`: do segundo em diante, `image-2.png`…
/// A ordem é a da fonte, então buscar de novo dá os mesmos nomes.
fn nomes_sem_repetir(externos: &[AnexoExterno]) -> Vec<String> {
    let mut usados: Vec<String> = Vec::new();
    for externo in externos {
        let nome = nome_seguro(&externo.nome);
        let (base, ext) = nome.rsplit_once('.').map_or((nome.as_str(), String::new()), |(b, e)| (b, format!(".{e}")));
        // O Windows não separa maiúsculas de minúsculas.
        let livre = |n: &String| !usados.iter().any(|u| u.to_lowercase() == n.to_lowercase());
        let escolhido = std::iter::once(nome.clone()).chain((2..).map(|i| format!("{base}-{i}{ext}"))).find(livre);
        usados.extend(escolhido);
    }
    usados
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::fluxo::apoio::ProjetoTeste;

    fn externo(nome: &str) -> AnexoExterno {
        AnexoExterno { nome: nome.into(), url: String::new(), autorizacao: None, bytes: None }
    }

    fn task(p: &ProjetoTeste) -> String {
        crate::fluxo::criar_task(&p.0, "Cupom").unwrap().task.id
    }

    fn nomes(a: &AnexosDaTask) -> Vec<&str> {
        a.arquivos.iter().map(|x| x.nome.as_str()).collect()
    }

    #[test]
    fn guarda_o_que_veio_e_diz_o_que_faltou() {
        let p = ProjetoTeste::novo("anexos-task");
        let id = task(&p);
        assert!(ler(&p.0, &id).unwrap().buscados_em.is_none());
        let lista = ["image.png", "IMAGE.png", "contrato.docx", "roda.exe", "caiu.pdf", "anexo-6"].map(externo).to_vec();
        guardar(&p.0, &id, lista.clone(), |a| match a.nome.as_str() {
            "caiu.pdf" => Err(regra!("O servidor respondeu 500.")),
            "roda.exe" => panic!("um programa nem chega a ser baixado"),
            _ => Ok(Baixado { conteudo: b"x".to_vec(), tipo: "image/png".into() }),
        })
        .unwrap();
        let a = ler(&p.0, &id).unwrap();
        assert_eq!(nomes(&a), ["IMAGE-2.png", "anexo-6.png", "contrato.docx", "image.png"]);
        assert_eq!(a.faltam.iter().map(|f| f.nome.as_str()).collect::<Vec<_>>(), ["roda.exe", "caiu.pdf"]);
        assert!(a.buscados_em.is_some());
        let prompt = para_o_prompt(&p.0, &id).unwrap();
        assert!(prompt.contains(&format!(".memoria/tasks/{id}/anexos/image.png")) && !prompt.iter().any(|c| c.ends_with("docx")));

        // Buscar de novo: os mesmos nomes, e uma queda não apaga o que já estava aqui.
        guardar(&p.0, &id, lista, |_| Err(regra!("sem rede"))).unwrap();
        assert_eq!(ler(&p.0, &id).unwrap().arquivos.len(), 4);
    }

    #[test]
    fn nome_de_fora_nunca_sai_da_pasta() {
        for ruim in ["../../decisoes.md", "a/b.md", "C:\\x.md", "..", "", " ", "a\nb.md", "a`b.md", "a.", ".gitignore"] {
            let n = nome_seguro(ruim);
            assert!(!n.is_empty() && !n.contains(['/', '\\', ':', '\n', '`']) && !n.contains("..") && !n.starts_with('.') && !n.ends_with('.'), "{ruim:?} → {n:?}");
            assert_eq!(nome_seguro(&n), n, "{ruim:?}");
        }
        let longo = nome_seguro(&("á".repeat(300) + ".png"));
        assert!(longo.chars().count() == MAXIMO_DO_NOME && longo.ends_with(".png"));
        assert_eq!(nome_seguro("Print de tela 2026-12-20.png"), "Print de tela 2026-12-20.png");
    }

    #[test]
    fn passa_do_maximo() {
        let p = ProjetoTeste::novo("anexos-maximo");
        let id = task(&p);
        guardar(&p.0, &id, (0..23).map(|i| externo(&format!("{i}.txt"))).collect(), |_| Ok(Baixado { conteudo: vec![b'a'], tipo: String::new() })).unwrap();
        let a = ler(&p.0, &id).unwrap();
        assert_eq!((a.arquivos.len(), a.faltam.len()), (20, 3));
    }
}
