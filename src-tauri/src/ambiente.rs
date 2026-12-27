//! Ambiente e dados de teste.
//!
//! **Variáveis de ambiente** (URLs, usuários, senhas de homologação):
//!
//! ```text
//! .memoria/ambiente/
//!   .gitignore        "*": nada daqui vai para o Git (o app cria antes de gravar)
//!   comum.env         valem para todas as tasks
//!   <task-id>.env     só desta task (vale por cima do comum)
//! ```
//!
//! Como chegam aos agentes sem passar pelo prompt:
//! 1. o **valor** vai como variável de ambiente do processo `claude` (e do comando
//!    de teste): os comandos que a IA roda no terminal enxergam `$BASE_URL`;
//! 2. no **prompt** vão só os **nomes**;
//! 3. o CLI é proibido de **ler** `.memoria/ambiente/` (`constituicao::regras_de_bloqueio`);
//! 4. tudo o que volta (resposta, progresso, saída dos testes) passa por `mascarar`:
//!    o valor de um segredo vira `‹NOME›`;
//! 5. o gate confere se algum segredo foi parar no código (`segredos_no_texto`).
//!
//! **Dados de teste** (payloads, massas, coleções `.http`): arquivos locais (a `.memoria` inteira fica fora do Git),
//! sem segredo, em `.memoria/dados/` (do projeto) e `.memoria/tasks/<id>/dados/`
//! (da task). Os agentes recebem a lista de caminhos e leem o que precisarem.

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use crate::armazem;
use crate::erro::Resultado;

/// Uma `NOME=valor`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Variavel {
    pub nome: String,
    pub valor: String,
    /// Tem cara de segredo (pelo nome)? Segredos são mascarados e caçados no código.
    pub segredo: bool,
}

/// Partes do nome que indicam segredo.
const PISTAS_DE_SEGREDO: &[&str] = &["SENHA", "PASSWORD", "PASS", "PWD", "TOKEN", "SECRET", "SEGREDO", "CHAVE", "KEY", "CREDENCIAL", "AUTH", "PRIVATE"];

/// Valores mais curtos que isto não são mascarados (trocariam letras soltas em todo canto).
const MINIMO_PARA_MASCARAR: usize = 4;

pub fn eh_segredo(nome: &str) -> bool {
    let n = nome.to_ascii_uppercase();
    PISTAS_DE_SEGREDO.iter().any(|p| n.contains(p))
}

/// Lê um `.env`: `NOME=valor` por linha, `#` comenta, aspas em volta são tiradas.
/// Devolve as variáveis e as linhas com problema (para a tela mostrar).
pub fn analisar(texto: &str) -> (Vec<Variavel>, Vec<String>) {
    let mut vars = Vec::new();
    let mut erros = Vec::new();
    for (n, linha) in texto.lines().enumerate() {
        let l = linha.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let l = l.strip_prefix("export ").unwrap_or(l);
        let Some((nome, valor)) = l.split_once('=') else {
            erros.push(format!("linha {}: falta o \"=\"", n + 1));
            continue;
        };
        let nome = nome.trim();
        let nome_valido = !nome.is_empty()
            && !nome.starts_with(|c: char| c.is_ascii_digit())
            && nome.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !nome_valido {
            erros.push(format!("linha {}: nome inválido \"{nome}\" (use letras, números e _)", n + 1));
            continue;
        }
        let valor = valor.trim();
        let valor = valor
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .or_else(|| valor.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')))
            .unwrap_or(valor);
        vars.push(Variavel { nome: nome.to_string(), valor: valor.to_string(), segredo: eh_segredo(nome) });
    }
    (vars, erros)
}

/// Junta o comum com o da task: a da task vale por cima (mesmo nome).
pub fn combinar(comum: Vec<Variavel>, da_task: Vec<Variavel>) -> Vec<Variavel> {
    let mut todas: Vec<Variavel> = comum.into_iter().filter(|c| !da_task.iter().any(|t| t.nome == c.nome)).collect();
    todas.extend(da_task);
    todas
}

/// As variáveis como pares (nome, valor), o formato do `Command::envs`.
pub fn pares(vars: &[Variavel]) -> Vec<(String, String)> {
    vars.iter().map(|v| (v.nome.clone(), v.valor.clone())).collect()
}

/// Troca o valor de cada segredo por `‹NOME›`. Os mais longos primeiro, para um
/// valor que contém outro não ficar meio mascarado.
pub fn mascarar(texto: &str, vars: &[Variavel]) -> String {
    let mut segredos: Vec<&Variavel> = vars.iter().filter(|v| v.segredo && v.valor.chars().count() >= MINIMO_PARA_MASCARAR).collect();
    segredos.sort_by_key(|v| std::cmp::Reverse(v.valor.len()));
    let mut saida = texto.to_string();
    for v in segredos {
        saida = saida.replace(&v.valor, &format!("‹{}›", v.nome));
    }
    saida
}

/// Mascara todos os textos de um JSON (a resposta de um agente), no lugar.
pub fn mascarar_json(valor: &mut Value, vars: &[Variavel]) {
    match valor {
        Value::String(s) => *s = mascarar(s, vars),
        Value::Array(itens) => itens.iter_mut().for_each(|i| mascarar_json(i, vars)),
        Value::Object(campos) => campos.values_mut().for_each(|v| mascarar_json(v, vars)),
        _ => {}
    }
}

/// Os nomes dos segredos cujo valor aparece no texto (ex.: no diff do código).
pub fn segredos_no_texto(texto: &str, vars: &[Variavel]) -> Vec<String> {
    vars.iter()
        .filter(|v| v.segredo && v.valor.chars().count() >= MINIMO_PARA_MASCARAR && texto.contains(&v.valor))
        .map(|v| v.nome.clone())
        .collect()
}

// ---------------------------------------------------------------------------
// Disco
// ---------------------------------------------------------------------------

pub fn pasta(projeto: &Path) -> PathBuf {
    armazem::pasta_memoria(projeto).join("ambiente")
}

/// `None` = o comum; `Some(id)` = o da task.
pub fn arquivo(projeto: &Path, task_id: Option<&str>) -> Resultado<PathBuf> {
    Ok(match task_id {
        None => pasta(projeto).join("comum.env"),
        Some(id) => {
            armazem::validar_id(id)?;
            pasta(projeto).join(format!("{id}.env"))
        }
    })
}

/// Grava o `.env` (e, antes, o `.gitignore` que tira a pasta do Git).
pub fn gravar(projeto: &Path, task_id: Option<&str>, texto: &str) -> Resultado<()> {
    let ignore = pasta(projeto).join(".gitignore");
    if !ignore.exists() {
        armazem::gravar(&ignore, "# Segredos locais: nada desta pasta vai para o Git.\n*\n")?;
    }
    armazem::gravar(&arquivo(projeto, task_id)?, texto)
}

pub fn ler_texto(projeto: &Path, task_id: Option<&str>) -> Resultado<String> {
    Ok(armazem::ler_ou_vazio(&arquivo(projeto, task_id)?))
}

/// As variáveis que valem para a task: comum + da task.
pub fn carregar(projeto: &Path, task_id: &str) -> Resultado<Vec<Variavel>> {
    let (comum, _) = analisar(&ler_texto(projeto, None)?);
    let (da_task, _) = analisar(&ler_texto(projeto, Some(task_id))?);
    Ok(combinar(comum, da_task))
}

/// Um arquivo de dados de teste.
#[derive(Debug, Clone, Serialize)]
pub struct ArquivoDado {
    /// Relativo ao projeto, com `/` (ex.: `.memoria/dados/pedido.json`).
    pub caminho: String,
    pub bytes: u64,
    /// `true` se é da task; `false` se é do projeto.
    pub da_task: bool,
}

pub fn pasta_dados(projeto: &Path, task_id: Option<&str>) -> Resultado<PathBuf> {
    Ok(match task_id {
        None => armazem::pasta_memoria(projeto).join("dados"),
        Some(id) => armazem::pasta_task(projeto, id)?.join("dados"),
    })
}

/// Os dados do projeto e, se pedido, os da task (até 200 arquivos, recursivo).
pub fn listar_dados(projeto: &Path, task_id: Option<&str>) -> Resultado<Vec<ArquivoDado>> {
    let mut lista = Vec::new();
    if let Some(id) = task_id {
        coletar(projeto, &pasta_dados(projeto, Some(id))?, true, &mut lista);
    }
    coletar(projeto, &pasta_dados(projeto, None)?, false, &mut lista);
    Ok(lista)
}

fn coletar(projeto: &Path, dir: &Path, da_task: bool, lista: &mut Vec<ArquivoDado>) {
    let Ok(entradas) = std::fs::read_dir(dir) else { return };
    let mut entradas: Vec<_> = entradas.filter_map(|e| e.ok()).collect();
    entradas.sort_by_key(|e| e.file_name());
    for e in entradas {
        if lista.len() >= 200 {
            return;
        }
        let caminho = e.path();
        if caminho.is_dir() {
            coletar(projeto, &caminho, da_task, lista);
        } else if let Ok(meta) = e.metadata() {
            let relativo = caminho.strip_prefix(projeto).unwrap_or(&caminho).to_string_lossy().replace('\\', "/");
            lista.push(ArquivoDado { caminho: relativo, bytes: meta.len(), da_task });
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn var(nome: &str, valor: &str) -> Variavel {
        Variavel { nome: nome.into(), valor: valor.into(), segredo: eh_segredo(nome) }
    }

    #[test]
    fn le_env_com_comentario_aspas_e_erros() {
        let (vars, erros) = analisar("# comentário\nBASE_URL=http://localhost:8080\nSENHA_QA=\"abc 123\"\nexport TOKEN='t0k3n'\nlinha ruim\n1X=2\n");
        assert_eq!(vars.len(), 3);
        assert_eq!(vars[1].valor, "abc 123");
        assert!(vars[1].segredo);
        assert!(!vars[0].segredo);
        assert_eq!(vars[2].nome, "TOKEN");
        assert_eq!(erros.len(), 2);
    }

    #[test]
    fn a_da_task_vale_por_cima() {
        let todas = combinar(vec![var("URL", "a"), var("USUARIO", "u")], vec![var("URL", "b")]);
        assert_eq!(todas.len(), 2);
        assert_eq!(todas.iter().find(|v| v.nome == "URL").unwrap().valor, "b");
    }

    #[test]
    fn mascara_so_segredos_e_os_longos_primeiro() {
        let vars = vec![var("BASE_URL", "http://h"), var("TOKEN", "abcd"), var("TOKEN_LONGO", "abcd-efgh")];
        let t = mascarar("curl http://h -H 'X: abcd-efgh' e abcd", &vars);
        assert_eq!(t, "curl http://h -H 'X: ‹TOKEN_LONGO›' e ‹TOKEN›");
    }

    #[test]
    fn mascara_dentro_do_json() {
        let mut v = serde_json::json!({"resultados": [{"evidencia": "senha=s3nh4!"}]});
        mascarar_json(&mut v, &[var("SENHA", "s3nh4!")]);
        assert_eq!(v["resultados"][0]["evidencia"], "senha=‹SENHA›");
    }

    #[test]
    fn acha_segredo_no_codigo() {
        let vars = vec![var("API_KEY", "sk-123456"), var("BASE_URL", "http://h")];
        assert_eq!(segredos_no_texto("+ let k = \"sk-123456\";\n+ let u = \"http://h\";", &vars), vec!["API_KEY"]);
    }

    #[test]
    fn grava_com_gitignore_e_carrega_combinado() {
        let dir = std::env::temp_dir().join(format!("tfl-ambiente-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        gravar(&dir, None, "URL=a\nSENHA=x1y2\n").unwrap();
        gravar(&dir, Some("001-t"), "URL=b\n").unwrap();
        assert!(pasta(&dir).join(".gitignore").exists());
        let vars = carregar(&dir, "001-t").unwrap();
        assert_eq!(vars.iter().find(|v| v.nome == "URL").unwrap().valor, "b");
        assert!(vars.iter().any(|v| v.nome == "SENHA"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
