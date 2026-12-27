//! Tudo o que o app lê e grava em disco passa por aqui.
//!
//! Layout dentro de cada projeto (o mínimo de arquivos possível):
//!
//! ```text
//! <projeto>/
//!   CLAUDE.md                     instruções do projeto (o Claude Code lê sozinho)
//!   .memoria/                     local: nunca vai para o Git (veja `garantir_fora_do_git`)
//!     .gitignore                  "*": tira a pasta inteira do Git, ele mesmo incluído
//!     README.md                   o que é esta pasta
//!     projeto.json                configuração (comando de teste, modelos…)
//!     decisoes.md                 decisões do projeto (só cresce no fim das tasks)
//!     constituicao.md             artigos do projeto e arquivos protegidos
//!     anexos/                     anexos da Constituição (veja anexos.rs)
//!     anexos.json                 quando consultar cada anexo
//!     ambiente/                   variáveis de teste (fora do Git: veja ambiente.rs)
//!     dados/                      dados de teste (payloads, massas)
//!     skills/<nome>.md            (opcional) skill personalizada de um agente
//!     tasks/<NNN-slug>/
//!       spec.md                   a spec SDD: é do dev, editável
//!       estado.json               o que o app controla: etapa, QA, revisões, custo
//!       conferido.json            o código que a verificação, a revisão e o QA viram
//! ```
//!
//! A cópia de segurança fica fora daqui, na pasta que o dev escolher
//! (`copia_da_memoria.rs`).
//!
//! Quatro proteções:
//! - **a `.memoria` fica fora do Git, sempre**: toda gravação lá dentro (e abrir
//!   o projeto) garante o `.memoria/.gitignore` com `*`;
//! - **ids validados**: o id de task vindo do front não pode ter `..` nem `/`,
//!   então nunca aponta para fora de `.memoria/tasks`;
//! - **gravação atômica**: grava num `.tmp` e renomeia. Se o app cair no meio,
//!   o arquivo antigo continua inteiro;
//! - **config ilegível nunca se perde**: um `projeto.json` com erro (ex.: uma vírgula
//!   sobrando) vale como o padrão, a tela avisa onde está o erro, e a primeira
//!   gravação por cima guarda antes uma cópia dele (`gravar_config`).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;

use crate::erro::Resultado;
use crate::modelo::{ConfigProjeto, Task};
use crate::regra;

pub const PASTA_MEMORIA: &str = ".memoria";

pub fn pasta_memoria(projeto: &Path) -> PathBuf {
    projeto.join(PASTA_MEMORIA)
}

/// Para o que grava na `.memoria`: sem ela preparada, gravar a criaria sem o `.gitignore`.
pub fn exigir_preparado(projeto: &Path) -> Resultado<()> {
    if pasta_memoria(projeto).is_dir() {
        return Ok(());
    }
    Err(regra!("Prepare o projeto antes."))
}

pub fn arquivo_config(projeto: &Path) -> PathBuf {
    pasta_memoria(projeto).join("projeto.json")
}

pub fn arquivo_decisoes(projeto: &Path) -> PathBuf {
    pasta_memoria(projeto).join("decisoes.md")
}

pub fn arquivo_constituicao(projeto: &Path) -> PathBuf {
    pasta_memoria(projeto).join("constituicao.md")
}

pub fn pasta_skills(projeto: &Path) -> PathBuf {
    pasta_memoria(projeto).join("skills")
}

pub fn pasta_tasks(projeto: &Path) -> PathBuf {
    pasta_memoria(projeto).join("tasks")
}

/// Pasta de uma task, depois de conferir o id.
pub fn pasta_task(projeto: &Path, id: &str) -> Resultado<PathBuf> {
    validar_id(id)?;
    Ok(pasta_tasks(projeto).join(id))
}

/// Confere que a pasta do projeto existe. Todo comando que recebe uma pasta do
/// front começa por aqui.
pub fn validar_projeto(pasta: &str) -> Resultado<PathBuf> {
    let p = PathBuf::from(pasta);
    if !p.is_dir() {
        return Err(regra!("A pasta do projeto não existe: {pasta}"));
    }
    Ok(p)
}

/// Id de task: `NNN-` + letras minúsculas, números e hífens.
pub fn validar_id(id: &str) -> Resultado<()> {
    let ok = id.len() >= 5
        && id.len() <= 80
        && id[..3].chars().all(|c| c.is_ascii_digit())
        && id.as_bytes()[3] == b'-'
        && id[4..].chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if ok {
        Ok(())
    } else {
        Err(regra!("Id de task inválido: {id}"))
    }
}

/// "Login com Google!" → "login-com-google".
pub fn slug(titulo: &str) -> String {
    let normal = crate::spec::normalizar(titulo);
    let mut s = String::new();
    for c in normal.chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c);
        } else if !s.ends_with('-') && !s.is_empty() {
            s.push('-');
        }
    }
    let s = s.trim_end_matches('-');
    // Limita o tamanho sem cortar no meio de uma palavra, se der.
    let cortado = if s.len() > 50 { s[..50].rsplit_once('-').map(|(a, _)| a).unwrap_or(&s[..50]) } else { s };
    if cortado.is_empty() { "task".into() } else { cortado.to_string() }
}

/// O `.gitignore` da `.memoria`: `*` ignora tudo lá dentro, ele mesmo incluído,
/// então a pasta some do Git sem mexer no `.gitignore` do projeto.
const GITIGNORE_MEMORIA: &str = "# Crivo: a .memoria é local e nunca vai para o Git (nem este arquivo).\n*\n";

/// Garante que a `.memoria` fique fora do Git: cria (ou conserta) o
/// `.memoria/.gitignore` com `*`. Se a pasta ainda não existe, não faz nada.
/// Devolve `true` quando precisou gravar.
///
/// Roda ao abrir o projeto e em toda gravação dentro da `.memoria` (`gravar`),
/// então vale também para projetos preparados antes desta regra existir.
/// O que já foi commitado continua no Git: `.gitignore` não tira arquivo
/// rastreado. Para isso a tela mostra o aviso (`git::arquivos_da_memoria`).
pub fn garantir_fora_do_git(memoria: &Path) -> Resultado<bool> {
    if !memoria.is_dir() {
        return Ok(false);
    }
    let arquivo = memoria.join(".gitignore");
    let ja_ignora = fs::read_to_string(&arquivo).map(|t| t.lines().any(|l| l.trim() == "*")).unwrap_or(false);
    if ja_ignora {
        return Ok(false);
    }
    // fs::write direto (e não `gravar`): `gravar` chama esta função.
    fs::write(&arquivo, GITIGNORE_MEMORIA)?;
    Ok(true)
}

/// Conta as gravações do app, para quem guarda uma leitura saber se ela envelheceu.
static VERSAO: AtomicU64 = AtomicU64::new(0);

pub fn versao() -> u64 {
    VERSAO.load(Ordering::SeqCst)
}

/// Algo mudou no disco sem passar por `gravar` (ex.: uma pasta apagada).
pub fn mudou() {
    VERSAO.fetch_add(1, Ordering::SeqCst);
}

/// Grava texto de forma atômica (arquivo temporário + rename).
/// Dentro da `.memoria`, garante antes que ela esteja fora do Git.
pub fn gravar(caminho: &Path, conteudo: &str) -> Resultado<()> {
    gravar_bytes(caminho, conteudo.as_bytes())
}

/// Como `gravar`, para qualquer conteúdo (os anexos podem ser PDF ou imagem).
pub fn gravar_bytes(caminho: &Path, conteudo: &[u8]) -> Resultado<()> {
    if let Some(pai) = caminho.parent() {
        fs::create_dir_all(pai)?;
    }
    if let Some(memoria) = caminho.ancestors().find(|a| a.file_name().is_some_and(|n| n == PASTA_MEMORIA)) {
        garantir_fora_do_git(memoria)?;
    }
    // "a.md" → "a.md.tmp" (e não "a.tmp", que poderia ser outro arquivo da pasta).
    let mut nome_tmp = caminho.file_name().unwrap_or_default().to_os_string();
    nome_tmp.push(".tmp");
    let tmp = caminho.with_file_name(nome_tmp);
    fs::write(&tmp, conteudo)?;
    fs::rename(&tmp, caminho)?;
    mudou();
    Ok(())
}

/// Lê texto; arquivo que não existe vira `""`.
pub fn ler_ou_vazio(caminho: &Path) -> String {
    fs::read_to_string(caminho).unwrap_or_default()
}

// --- Configuração ----------------------------------------------------------

/// Por que o `projeto.json` não pôde ser lido, e onde está o erro.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ConfigIlegivel {
    /// Linha e coluna do erro (0 = o arquivo nem é um texto que dê para ler).
    pub linha: usize,
    pub coluna: usize,
    /// O erro como o leitor de JSON (ou o sistema) o descreve, em inglês.
    pub detalhe: String,
}

/// O `projeto.json`, ou por que ele não pôde ser lido. Sem arquivo (ou com ele
/// vazio), é o padrão.
fn interpretar_config(projeto: &Path) -> Result<ConfigProjeto, ConfigIlegivel> {
    let sem_lugar = |detalhe: String| ConfigIlegivel { linha: 0, coluna: 0, detalhe };
    let bytes = match fs::read(arquivo_config(projeto)) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(ConfigProjeto::default()),
        Err(e) => return Err(sem_lugar(e.to_string())),
    };
    let texto = String::from_utf8(bytes).map_err(|e| sem_lugar(e.to_string()))?;
    // O Bloco de Notas e o PowerShell podem gravar uma marca (BOM) no começo.
    let texto = texto.trim_start_matches('\u{feff}');
    if texto.trim().is_empty() {
        return Ok(ConfigProjeto::default());
    }
    serde_json::from_str(texto).map_err(|e| ConfigIlegivel { linha: e.line(), coluna: e.column(), detalhe: e.to_string() })
}

/// Config ilegível não pode travar o app: vale o padrão, e a tela avisa
/// (`config_ilegivel`).
pub fn ler_config(projeto: &Path) -> ConfigProjeto {
    interpretar_config(projeto).unwrap_or_default()
}

/// O erro do `projeto.json`, se houver, para a tela mostrar.
pub fn config_ilegivel(projeto: &Path) -> Option<ConfigIlegivel> {
    interpretar_config(projeto).err()
}

/// Grava a config. Se a que está lá é ilegível, guarda antes uma cópia: o que se
/// grava parte do padrão, e o que você tinha escrito sumiria.
pub fn gravar_config(projeto: &Path, config: &ConfigProjeto) -> Resultado<()> {
    let arquivo = arquivo_config(projeto);
    if config_ilegivel(projeto).is_some() {
        let copia = format!("projeto.ilegivel-{}.json", chrono::Local::now().format("%Y%m%d-%H%M%S"));
        fs::copy(&arquivo, arquivo.with_file_name(copia))?;
    }
    gravar(&arquivo, &serde_json::to_string_pretty(config)?)
}

// --- Tasks -----------------------------------------------------------------

pub fn ler_task(projeto: &Path, id: &str) -> Resultado<Task> {
    let caminho = pasta_task(projeto, id)?.join("estado.json");
    let texto = fs::read_to_string(&caminho).map_err(|_| regra!("A task {id} não existe neste projeto."))?;
    Ok(serde_json::from_str(&texto)?)
}

pub fn gravar_task(projeto: &Path, task: &Task) -> Resultado<()> {
    let caminho = pasta_task(projeto, &task.id)?.join("estado.json");
    gravar(&caminho, &serde_json::to_string_pretty(task)?)
}

pub fn ler_spec(projeto: &Path, id: &str) -> Resultado<String> {
    Ok(ler_ou_vazio(&pasta_task(projeto, id)?.join("spec.md")))
}

pub fn gravar_spec(projeto: &Path, id: &str, texto: &str) -> Resultado<()> {
    gravar(&pasta_task(projeto, id)?.join("spec.md"), texto)
}

/// Todas as tasks do projeto, da mais nova para a mais antiga.
pub fn listar_tasks(projeto: &Path) -> Vec<Task> {
    listar_so(projeto)
}

/// Como `listar_tasks`, mas só com os campos que `T` tem: numa lista longa, o resto
/// (histórico, evidências) nem vira objeto.
pub fn listar_so<T: serde::de::DeserializeOwned>(projeto: &Path) -> Vec<T> {
    let Ok(entradas) = fs::read_dir(pasta_tasks(projeto)) else { return Vec::new() };
    let mut ids: Vec<String> = entradas
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .filter(|nome| validar_id(nome).is_ok())
        .collect();
    ids.sort_by(|a, b| b.cmp(a));
    ids.into_iter().filter_map(|id| serde_json::from_str(&ler_ou_vazio(&pasta_tasks(projeto).join(id).join("estado.json"))).ok()).collect()
}

/// Próximo número livre: maior `NNN` existente + 1.
pub fn proximo_numero(projeto: &Path) -> u32 {
    let Ok(entradas) = fs::read_dir(pasta_tasks(projeto)) else { return 1 };
    entradas
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().to_str().and_then(|n| n.get(..3)).and_then(|n| n.parse::<u32>().ok()))
        .max()
        .map(|n| n + 1)
        .unwrap_or(1)
}

// --- Skills personalizadas -------------------------------------------------

pub fn arquivo_skill(projeto: &Path, skill: &str) -> PathBuf {
    pasta_skills(projeto).join(format!("{skill}.md"))
}

/// A skill do projeto, se existir.
pub fn ler_skill_personalizada(projeto: &Path, skill: &str) -> Option<String> {
    fs::read_to_string(arquivo_skill(projeto, skill)).ok().filter(|s| !s.trim().is_empty())
}

// --- Projetos recentes (fora dos projetos: na pasta de dados do app) -------

pub fn ler_recentes(dir_app: &Path) -> Vec<String> {
    let texto = ler_ou_vazio(&dir_app.join("recentes.json"));
    serde_json::from_str::<Vec<String>>(&texto).unwrap_or_default().into_iter().filter(|p| Path::new(p).is_dir()).collect()
}

/// Põe a pasta no topo da lista (máximo 8).
pub fn lembrar_recente(dir_app: &Path, pasta: &str) -> Resultado<()> {
    let mut lista = ler_recentes(dir_app);
    lista.retain(|p| p != pasta);
    lista.insert(0, pasta.to_string());
    lista.truncate(8);
    gravar(&dir_app.join("recentes.json"), &serde_json::to_string_pretty(&lista)?)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn slug_sem_acento_e_sem_simbolos() {
        assert_eq!(slug("Login com Google!"), "login-com-google");
        assert_eq!(slug("  Ação: rápida  "), "acao-rapida");
        assert_eq!(slug("!!!"), "task");
    }

    #[test]
    fn id_que_sai_da_pasta_e_recusado() {
        assert!(validar_id("001-login").is_ok());
        assert!(validar_id("../../etc").is_err());
        assert!(validar_id("001-a/b").is_err());
        assert!(validar_id("abc-def").is_err());
    }

    #[test]
    fn gravar_na_memoria_tira_a_pasta_do_git_e_conserta_o_ignore() {
        let dir = std::env::temp_dir().join(format!("tfl-ignore-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let ignore = pasta_memoria(&dir).join(".gitignore");

        // Fora da .memoria: nada de .gitignore.
        gravar(&dir.join("CLAUDE.md"), "x").unwrap();
        assert!(!ignore.exists());

        // Qualquer gravação lá dentro cria o .gitignore com "*".
        gravar(&pasta_tasks(&dir).join("001-a").join("spec.md"), "# A").unwrap();
        assert!(fs::read_to_string(&ignore).unwrap().lines().any(|l| l == "*"));

        // Alguém mudou o .gitignore: a próxima gravação conserta.
        fs::write(&ignore, "decisoes.md\n").unwrap();
        gravar(&arquivo_decisoes(&dir), "# Decisões").unwrap();
        assert!(fs::read_to_string(&ignore).unwrap().lines().any(|l| l == "*"));
        assert!(!garantir_fora_do_git(&pasta_memoria(&dir)).unwrap(), "já certo: não regrava");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn config_ilegivel_avisa_onde_e_nao_se_perde_ao_gravar() {
        let dir = std::env::temp_dir().join(format!("tfl-config-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(pasta_memoria(&dir)).unwrap();
        let copias = || -> Vec<String> {
            let nomes = fs::read_dir(pasta_memoria(&dir)).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap());
            nomes.filter(|n| n.starts_with("projeto.ilegivel-")).collect()
        };
        assert_eq!(config_ilegivel(&dir), None, "sem arquivo não é erro");

        // Uma vírgula sobrando, como numa edição à mão.
        let meu = "{\n  \"comando_teste\": \"npm test\",\n  \"nota_minima\": 9.5,\n}";
        fs::write(arquivo_config(&dir), meu).unwrap();
        assert_eq!(config_ilegivel(&dir).unwrap().linha, 4);
        let mut config = ler_config(&dir);
        assert_eq!(config, ConfigProjeto::default());

        // Gravar por cima guarda o que estava lá; gravar de novo não faz outra cópia.
        config.comando_teste = "cargo test".into();
        gravar_config(&dir, &config).unwrap();
        gravar_config(&dir, &config).unwrap();
        assert_eq!(copias().len(), 1);
        assert_eq!(fs::read_to_string(pasta_memoria(&dir).join(&copias()[0])).unwrap(), meu);
        assert_eq!((config_ilegivel(&dir), ler_config(&dir).comando_teste.as_str()), (None, "cargo test"));

        // UTF-16 (o ">" do PowerShell antigo): não é texto que dê para ler.
        fs::write(arquivo_config(&dir), [0xff, 0xfe, b'{', 0, b'}', 0]).unwrap();
        assert_eq!(config_ilegivel(&dir).unwrap().linha, 0);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn config_com_bom_e_lida() {
        let dir = std::env::temp_dir().join(format!("tfl-bom-{}", std::process::id()));
        fs::create_dir_all(pasta_memoria(&dir)).unwrap();
        fs::write(arquivo_config(&dir), "\u{feff}{\"comando_teste\": \"npm test\"}").unwrap();
        assert_eq!((config_ilegivel(&dir), ler_config(&dir).comando_teste.as_str()), (None, "npm test"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn grava_e_le_task_numa_pasta_temporaria() {
        let dir = std::env::temp_dir().join(format!("tfl-teste-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let t = Task { id: "001-teste".into(), titulo: "Teste".into(), ..Default::default() };
        gravar_task(&dir, &t).unwrap();
        assert_eq!(ler_task(&dir, "001-teste").unwrap().titulo, "Teste");
        assert_eq!(proximo_numero(&dir), 2);
        assert_eq!(listar_tasks(&dir).len(), 1);
        fs::remove_dir_all(&dir).unwrap();
    }
}
