//! Workspaces: vários projetos sob o mesmo escopo, como no VS Code.
//!
//! Um workspace tem **pasta própria** (fora dos projetos, na pasta de dados do
//! app) com uma `.memoria/` igual à de um projeto. Por isso quase todo o app
//! funciona nele sem saber a diferença: tasks, spec, decisões, Constituição,
//! ambiente, equipe e a Entrada são os mesmos arquivos, só que valem para todos.
//!
//! ```text
//! <dados do app>/workspaces/<slug>/
//!   <slug>.code-workspace        o mesmo workspace para o VS Code (veja `gravar_vscode`)
//!   CLAUDE.md                    aprendizados que valem para todos os projetos
//!   .memoria/
//!     workspace.json             o nome e os projetos (este arquivo o define)
//!     …                          o resto, como em qualquer projeto (armazem.rs)
//! ```
//!
//! O que muda em relação a um projeto:
//! - **não tem código**: o diff, os testes e os gates olham os projetos dele
//!   (`multiprojeto.rs`, `Membro::so_memoria`);
//! - **task do workspace** nasce com todos os projetos dele;
//! - **o que é do workspace desce para os projetos**: a Constituição, as decisões
//!   e os aprendizados valem também nas tasks de cada projeto (`do_projeto`).
//!
//! A pasta de cada projeto continua como está: entrar ou sair de um workspace
//! não grava nada nela.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::armazem;
use crate::constituicao::{self, Constituicao};
use crate::erro::Resultado;
use crate::modelo::{ConfigProjeto, Etapa, ProjetoDaTask};
use crate::multiprojeto::normalizar;
use crate::projeto;
use crate::regra;

/// Onde ficam todos os workspaces. Definida uma vez, quando o app abre: assim
/// qualquer camada descobre os workspaces de um projeto só pela pasta dele.
static RAIZ: OnceLock<PathBuf> = OnceLock::new();

pub fn iniciar(dir_app: &Path) {
    let _ = RAIZ.set(dir_app.join("workspaces"));
}

fn raiz() -> Option<&'static Path> {
    // Nos testes: uma pasta temporária por processo (cada teste usa o seu nome).
    if cfg!(test) {
        return Some(RAIZ.get_or_init(|| std::env::temp_dir().join(format!("crivo-workspaces-{}", std::process::id()))));
    }
    RAIZ.get().map(PathBuf::as_path)
}

/// O `workspace.json`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Workspace {
    pub nome: String,
    /// Os projetos e o papel de cada um ("API do backend").
    pub projetos: Vec<ProjetoDaTask>,
}

/// Um workspace na lista do Início.
#[derive(Serialize, Clone, Debug)]
pub struct ItemWorkspace {
    pub nome: String,
    pub pasta: String,
    /// Os nomes dos projetos.
    pub projetos: Vec<String>,
    pub tasks_em_andamento: usize,
}

/// O que veio de um `.code-workspace` do VS Code (para conferir antes de criar).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Importado {
    pub nome: String,
    pub projetos: Vec<ProjetoDaTask>,
    /// Pastas que não dão para usar (remotas ou que não existem neste PC).
    pub ignoradas: Vec<String>,
}

fn arquivo(pasta: &Path) -> PathBuf {
    armazem::pasta_memoria(pasta).join("workspace.json")
}

/// O arquivo que o VS Code abre: `<slug>/<slug>.code-workspace`.
pub fn arquivo_vscode(pasta: &Path) -> PathBuf {
    let slug = pasta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    pasta.join(format!("{slug}.code-workspace"))
}

/// Esta pasta é a de um workspace? Só vale direto na raiz dos workspaces: um
/// `workspace.json` dentro de um projeto qualquer não muda nada.
pub fn eh_workspace(pasta: &Path) -> bool {
    let na_raiz = match (raiz(), pasta.parent()) {
        (Some(r), Some(pai)) => normalizar(r) == normalizar(pai),
        _ => false,
    };
    na_raiz && arquivo(pasta).is_file()
}

/// A definição do workspace (`None` se a pasta não é de um).
pub fn ler(pasta: &Path) -> Option<Workspace> {
    if !eh_workspace(pasta) {
        return None;
    }
    Some(serde_json::from_str(&armazem::ler_ou_vazio(&arquivo(pasta))).unwrap_or_default())
}

/// O nome para mostrar: o do workspace ou, num projeto, o da pasta.
pub fn nome(pasta: &Path) -> String {
    let da_pasta = || pasta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| pasta.display().to_string());
    ler(pasta).map(|w| w.nome).filter(|n| !n.trim().is_empty()).unwrap_or_else(da_pasta)
}

/// As pastas de todos os workspaces.
fn pastas() -> Vec<PathBuf> {
    let Some(entradas) = raiz().and_then(|r| std::fs::read_dir(r).ok()) else { return Vec::new() };
    let mut lista: Vec<PathBuf> = entradas.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| eh_workspace(p)).collect();
    lista.sort();
    lista
}

pub fn listar() -> Vec<ItemWorkspace> {
    let mut lista: Vec<ItemWorkspace> = pastas()
        .into_iter()
        .map(|p| ItemWorkspace {
            nome: nome(&p),
            projetos: ler(&p).unwrap_or_default().projetos.iter().map(|m| nome(Path::new(&m.pasta))).collect(),
            tasks_em_andamento: armazem::listar_tasks(&p).iter().filter(|t| t.etapa != Etapa::Concluida).count(),
            pasta: p.display().to_string(),
        })
        .collect();
    lista.sort_by_key(|w| w.nome.to_lowercase());
    lista
}

/// Os workspaces de que este projeto faz parte (as pastas deles).
pub fn do_projeto(projeto: &Path) -> Vec<PathBuf> {
    let alvo = normalizar(projeto);
    pastas().into_iter().filter(|w| ler(w).is_some_and(|w| w.projetos.iter().any(|p| normalizar(Path::new(&p.pasta)) == alvo))).collect()
}

/// A Constituição de cada workspace do projeto, com o nome dele.
pub fn constituicoes_do_projeto(projeto: &Path) -> Vec<(String, Constituicao)> {
    do_projeto(projeto)
        .into_iter()
        .map(|w| (nome(&w), constituicao::analisar(&armazem::ler_ou_vazio(&armazem::arquivo_constituicao(&w)))))
        .filter(|(_, c)| !c.artigos.is_empty() || !c.protegidos.is_empty())
        .collect()
}

/// As decisões em vigor no projeto: as dele e, depois, as dos workspaces dele
/// (cada título diz de qual workspace veio).
pub fn decisoes_em_vigor(projeto: &Path) -> String {
    let mut texto = armazem::ler_ou_vazio(&armazem::arquivo_decisoes(projeto));
    for w in do_projeto(projeto) {
        let nome = nome(&w);
        let dele = armazem::ler_ou_vazio(&armazem::arquivo_decisoes(&w));
        // Só da primeira decisão em diante: o começo do arquivo é explicação.
        for linha in dele.lines().skip_while(|l| !l.starts_with("## ")) {
            if linha.starts_with("## ") {
                texto.push_str(&format!("\n{linha} (workspace {nome})\n"));
            } else {
                texto.push_str(&format!("{linha}\n"));
            }
        }
    }
    texto
}

// ---------------------------------------------------------------------------
// Criar, mudar e apagar
// ---------------------------------------------------------------------------

/// Confere o nome e os projetos: pastas que existem, sem repetir e sem outro workspace.
fn validar(nome: &str, projetos: &[ProjetoDaTask]) -> Resultado<Workspace> {
    if nome.trim().is_empty() {
        return Err(regra!("Dê um nome ao workspace."));
    }
    let mut limpos: Vec<ProjetoDaTask> = Vec::new();
    for p in projetos {
        let pasta = PathBuf::from(p.pasta.trim());
        if !pasta.is_dir() {
            return Err(regra!("A pasta não existe: {}", pasta.display()));
        }
        if eh_workspace(&pasta) {
            return Err(regra!("Um workspace não entra dentro de outro: escolha as pastas dos projetos."));
        }
        if limpos.iter().any(|l| normalizar(Path::new(&l.pasta)) == normalizar(&pasta)) {
            continue;
        }
        limpos.push(ProjetoDaTask { pasta: pasta.display().to_string(), papel: p.papel.trim().to_string() });
    }
    if limpos.is_empty() {
        return Err(regra!("Inclua ao menos um projeto no workspace."));
    }
    Ok(Workspace { nome: nome.trim().to_string(), projetos: limpos })
}

fn gravar(pasta: &Path, w: &Workspace) -> Resultado<()> {
    armazem::gravar(&arquivo(pasta), &serde_json::to_string_pretty(w)?)?;
    gravar_vscode(pasta, w)
}

/// Cria o workspace e a `.memoria` dele. A equipe (ferramenta, modelo, regras de
/// cada agente) começa igual à do primeiro projeto que já tiver uma.
pub fn criar(nome: &str, projetos: &[ProjetoDaTask]) -> Resultado<PathBuf> {
    let w = validar(nome, projetos)?;
    let raiz = raiz().ok_or_else(|| regra!("Sem pasta de dados do app."))?;
    let slug = armazem::slug(&w.nome);
    let pasta = (1..).map(|n| raiz.join(if n == 1 { slug.clone() } else { format!("{slug}-{n}") })).find(|p| !p.exists()).unwrap_or_else(|| raiz.join(&slug));
    std::fs::create_dir_all(armazem::pasta_memoria(&pasta))?;
    gravar(&pasta, &w)?;
    projeto::preparar(&pasta, false)?;
    if let Some(modelo) = w.projetos.iter().map(|p| PathBuf::from(&p.pasta)).find(|p| armazem::arquivo_config(p).is_file()) {
        let (dele, mut config) = (armazem::ler_config(&modelo), armazem::ler_config(&pasta));
        config.equipe = dele.equipe;
        armazem::gravar_config(&pasta, &config)?;
    }
    Ok(pasta)
}

/// A configuração que vale na pasta aberta: a dela ou, num workspace, com o que
/// vem dos projetos dele.
pub fn config_em_vigor(pasta: &Path) -> ConfigProjeto {
    match ler(pasta) {
        Some(w) => com_a_dos_projetos(armazem::ler_config(pasta), w.projetos.iter().map(|p| Path::new(&p.pasta))),
        None => armazem::ler_config(pasta),
    }
}

/// Comando de teste, branch base, nota mínima, limite do diff e executáveis não
/// são do workspace: vêm dos projetos já preparados (a nota mais exigente, o maior
/// limite). O comando de teste some daqui porque cada projeto roda o dele.
pub fn com_a_dos_projetos<'a>(mut config: ConfigProjeto, projetos: impl Iterator<Item = &'a Path>) -> ConfigProjeto {
    config.comando_teste.clear();
    let deles: Vec<ConfigProjeto> = projetos.filter(|p| armazem::arquivo_config(p).is_file()).map(armazem::ler_config).collect();
    if deles.is_empty() {
        return config;
    }
    config.nota_minima = deles.iter().map(|c| c.nota_minima).fold(0.0, f64::max);
    config.limite_diff = deles.iter().map(|c| c.limite_diff).max().unwrap_or(config.limite_diff);
    let primeiro = |valor: fn(&ConfigProjeto) -> &String| deles.iter().map(valor).find(|v| !v.trim().is_empty()).cloned().unwrap_or_default();
    config.executavel_claude = primeiro(|c| &c.executavel_claude);
    config.executavel_copilot = primeiro(|c| &c.executavel_copilot);
    config
}

/// Muda o nome e os projetos. A pasta do workspace continua a mesma. As tasks já
/// criadas ficam com os projetos que têm.
pub fn salvar(pasta: &Path, nome: &str, projetos: &[ProjetoDaTask]) -> Resultado<()> {
    if !eh_workspace(pasta) {
        return Err(regra!("Esta pasta não é de um workspace."));
    }
    gravar(pasta, &validar(nome, projetos)?)
}

/// Apaga o workspace: a pasta dele, com as tasks e a memória do workspace. As
/// pastas dos projetos não são tocadas.
pub fn apagar(pasta: &Path) -> Resultado<()> {
    if !eh_workspace(pasta) {
        return Err(regra!("Esta pasta não é de um workspace."));
    }
    Ok(std::fs::remove_dir_all(pasta)?)
}

// ---------------------------------------------------------------------------
// VS Code: o arquivo .code-workspace
// ---------------------------------------------------------------------------

/// Grava o `.code-workspace` com os mesmos projetos (e a pasta do workspace, onde
/// está a memória). O que você tiver posto nele pelo VS Code (configurações,
/// extensões, tarefas) fica: só a lista de pastas é trocada.
fn gravar_vscode(pasta: &Path, w: &Workspace) -> Resultado<()> {
    let destino = arquivo_vscode(pasta);
    let mut json: Value = serde_json::from_str(&sem_comentarios(&armazem::ler_ou_vazio(&destino))).unwrap_or_else(|_| json!({}));
    if !json.is_object() {
        json = json!({});
    }
    let mut pastas: Vec<Value> = w.projetos.iter().map(|p| json!({ "path": p.pasta })).collect();
    pastas.push(json!({ "name": format!("Crivo · {}", w.nome), "path": "." }));
    json["folders"] = Value::Array(pastas);
    armazem::gravar(&destino, &serde_json::to_string_pretty(&json)?)
}

/// Lê um `.code-workspace` do VS Code. Nada é criado: a tela mostra o que veio e
/// você confirma. Caminho relativo parte da pasta do arquivo, como no VS Code.
pub fn importar_vscode(arquivo: &Path) -> Resultado<Importado> {
    let texto = std::fs::read_to_string(arquivo)?;
    let json: Value = serde_json::from_str(&sem_comentarios(&texto)).map_err(|e| regra!("O arquivo não é um .code-workspace válido: {e}"))?;
    let base = arquivo.parent().unwrap_or(Path::new("."));
    let mut importado = Importado {
        nome: arquivo.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        projetos: Vec::new(),
        ignoradas: Vec::new(),
    };
    for f in json["folders"].as_array().cloned().unwrap_or_default() {
        let Some(caminho) = f["path"].as_str() else {
            // Pasta remota (SSH, contêiner): o Crivo só trabalha com as deste PC.
            importado.ignoradas.push(f["uri"].as_str().unwrap_or("?").to_string());
            continue;
        };
        // `components()` tira os "./" e o canonicalize resolve os "../" (quando existe).
        let pasta = base.join(caminho);
        if !pasta.is_dir() {
            importado.ignoradas.push(caminho.to_string());
            continue;
        }
        let pasta = sem_pontos(&pasta);
        if eh_workspace(&pasta) {
            continue; // um arquivo gerado pelo próprio Crivo: a memória dele não é projeto
        }
        importado.projetos.push(ProjetoDaTask { pasta: pasta.display().to_string(), papel: f["name"].as_str().unwrap_or_default().to_string() });
    }
    if importado.projetos.is_empty() {
        return Err(regra!("Esse workspace do VS Code não tem nenhuma pasta que exista neste PC."));
    }
    Ok(importado)
}

/// "C:/a/ws/../api/." → "C:/a/api", sem seguir links (o `canonicalize` do Windows
/// devolveria um caminho `\\?\…`, que não é o que o dev reconhece).
fn sem_pontos(caminho: &Path) -> PathBuf {
    use std::path::Component;
    let mut limpo = PathBuf::new();
    for parte in caminho.components() {
        match parte {
            Component::CurDir => {}
            Component::ParentDir => {
                limpo.pop();
            }
            outra => limpo.push(outra),
        }
    }
    limpo
}

/// O VS Code aceita comentários e vírgula sobrando no JSON; o serde não. Tira os
/// dois, sem mexer no que está dentro de textos.
fn sem_comentarios(texto: &str) -> String {
    let mut saida = String::with_capacity(texto.len());
    let mut resto = texto.chars().peekable();
    let mut em_texto = false;
    while let Some(c) = resto.next() {
        if em_texto {
            saida.push(c);
            if c == '\\' {
                saida.extend(resto.next());
            } else if c == '"' {
                em_texto = false;
            }
            continue;
        }
        match (c, resto.peek()) {
            ('"', _) => {
                em_texto = true;
                saida.push(c);
            }
            ('/', Some('/')) => while resto.next_if(|c| *c != '\n').is_some() {},
            ('/', Some('*')) => {
                resto.next();
                let mut anterior = ' ';
                for c in resto.by_ref() {
                    if anterior == '*' && c == '/' {
                        break;
                    }
                    anterior = c;
                }
            }
            (']' | '}', _) => {
                // Vírgula sobrando antes de fechar.
                let fim = saida.trim_end().len();
                if saida[..fim].ends_with(',') {
                    saida.truncate(fim - 1);
                }
                saida.push(c);
            }
            _ => saida.push(c),
        }
    }
    saida
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Pastas temporárias de um teste, apagadas no fim (e o workspace criado nele).
    struct Cenario {
        dir: PathBuf,
        workspaces: Vec<PathBuf>,
    }
    impl Cenario {
        fn novo(nome: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("crivo-ws-{nome}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self { dir, workspaces: Vec::new() }
        }
        fn projeto(&self, nome: &str) -> ProjetoDaTask {
            let p = self.dir.join(nome);
            std::fs::create_dir_all(&p).unwrap();
            ProjetoDaTask { pasta: p.display().to_string(), papel: String::new() }
        }
        fn workspace(&mut self, nome: &str, projetos: &[ProjetoDaTask]) -> PathBuf {
            let w = criar(nome, projetos).unwrap();
            self.workspaces.push(w.clone());
            w
        }
    }
    impl Drop for Cenario {
        fn drop(&mut self) {
            for p in self.workspaces.iter().chain([&self.dir]) {
                let _ = std::fs::remove_dir_all(p);
            }
        }
    }

    #[test]
    fn cria_com_memoria_propria_e_acha_pelo_projeto() {
        let mut c = Cenario::novo("criar");
        let (api, app) = (c.projeto("api"), c.projeto("app"));
        projeto::preparar(Path::new(&api.pasta), false).unwrap();
        let mut config = armazem::ler_config(Path::new(&api.pasta));
        config.nota_minima = 9.0;
        armazem::gravar_config(Path::new(&api.pasta), &config).unwrap();

        let w = c.workspace("Loja de Criar", &[api.clone(), app.clone(), api.clone()]);
        assert_eq!(ler(&w).unwrap().projetos.len(), 2, "o repetido não entra");
        assert_eq!(nome(&w), "Loja de Criar");
        assert!(armazem::arquivo_decisoes(&w).is_file() && armazem::arquivo_constituicao(&w).is_file());
        assert_eq!(config_em_vigor(&w).nota_minima, 9.0, "a nota mínima é a dos projetos");
        // Um teste guardado no workspace (de versões antigas) não roda mais.
        armazem::gravar_config(&w, &ConfigProjeto { comando_teste: "exit 1".into(), ..Default::default() }).unwrap();
        assert!(config_em_vigor(&w).comando_teste.is_empty());
        assert_eq!(do_projeto(Path::new(&app.pasta)), vec![w.clone()]);
        assert!(!armazem::pasta_memoria(Path::new(&app.pasta)).exists(), "a pasta do projeto não é tocada");
        assert!(listar().iter().any(|i| i.nome == "Loja de Criar" && i.projetos == ["api", "app"]));

        // Mesmo nome: outra pasta. Tirar um projeto: ele deixa de ver o workspace.
        let w2 = c.workspace("Loja de Criar", &[api.clone()]);
        assert_ne!(w, w2);
        salvar(&w, "Loja", &[api]).unwrap();
        assert!(do_projeto(Path::new(&app.pasta)).is_empty());
        apagar(&w).unwrap();
        assert!(!w.exists() && Path::new(&app.pasta).is_dir());
    }

    #[test]
    fn recusa_o_que_nao_serve_e_so_apaga_workspace() {
        let mut c = Cenario::novo("recusa");
        let api = c.projeto("api");
        assert!(criar("", &[api.clone()]).is_err());
        assert!(criar("X", &[]).is_err());
        assert!(criar("X", &[ProjetoDaTask { pasta: "Z:/nao/existe".into(), papel: String::new() }]).is_err());
        let w = c.workspace("Recusa", &[api.clone()]);
        assert!(criar("Y", &[ProjetoDaTask { pasta: w.display().to_string(), papel: String::new() }]).is_err(), "workspace dentro de workspace");
        // Um projeto que tenha um workspace.json não vira workspace (nem pode ser apagado).
        armazem::gravar(&arquivo(Path::new(&api.pasta)), "{}").unwrap();
        assert!(!eh_workspace(Path::new(&api.pasta)));
        assert!(apagar(Path::new(&api.pasta)).is_err());
    }

    #[test]
    fn decisoes_e_constituicao_do_workspace_valem_no_projeto() {
        let mut c = Cenario::novo("heranca");
        let api = c.projeto("api");
        let pasta = Path::new(&api.pasta).to_path_buf();
        let w = c.workspace("Herança", &[api]);
        armazem::gravar(&armazem::arquivo_decisoes(&pasta), "# D\n\n## 2026-01-01 · Do projeto\n\nx\n").unwrap();
        armazem::gravar(&armazem::arquivo_decisoes(&w), "# D\n\nexplicação\n\n## 2026-01-02 · Erros em RFC 7807\n\ny\n").unwrap();
        armazem::gravar(&armazem::arquivo_constituicao(&w), "## Artigos\n- Toda rota tem versão.\n\n## Arquivos protegidos\n- infra/**\n").unwrap();
        let d = decisoes_em_vigor(&pasta);
        assert!(d.contains("## 2026-01-01 · Do projeto\n") && d.contains("## 2026-01-02 · Erros em RFC 7807 (workspace Herança)"), "{d}");
        assert!(!d.contains("explicação"));
        let r = constituicoes_do_projeto(&pasta);
        assert_eq!((r[0].0.as_str(), r[0].1.artigos.len(), r[0].1.protegidos[0].as_str()), ("Herança", 1, "infra/**"));
        assert!(!decisoes_em_vigor(&w).contains("(workspace"), "no próprio workspace, são só as dele");
    }

    #[test]
    fn code_workspace_vai_e_volta_e_guarda_o_que_e_do_vscode() {
        let mut c = Cenario::novo("vscode");
        let (api, app) = (c.projeto("api"), c.projeto("app"));
        // Um arquivo do VS Code: comentários, vírgula sobrando, caminho relativo e pasta remota.
        let do_vscode = c.dir.join("ws").join("Minha Loja.code-workspace");
        std::fs::create_dir_all(do_vscode.parent().unwrap()).unwrap();
        std::fs::write(
            &do_vscode,
            "{\n  // as pastas\n  \"folders\": [\n    { \"path\": \"../api\", \"name\": \"API // v2\" },\n    { \"path\": \"../sumiu\" },\n    { \"uri\": \"vscode-remote://ssh/x\" },\n    { \"path\": \"../app\" }, /* fim */\n  ],\n}\n",
        )
        .unwrap();
        let i = importar_vscode(&do_vscode).unwrap();
        assert_eq!(i.nome, "Minha Loja");
        assert_eq!(i.projetos.iter().map(|p| p.pasta.as_str()).collect::<Vec<_>>(), vec![api.pasta.as_str(), app.pasta.as_str()]);
        assert_eq!(i.projetos[0].papel, "API // v2", "// dentro de um texto não é comentário");
        assert_eq!(i.ignoradas, vec!["../sumiu", "vscode-remote://ssh/x"]);

        // O que o Crivo gera: os projetos e a memória; o resto do arquivo fica.
        let w = c.workspace("Vai e Volta", &i.projetos);
        let gerado = arquivo_vscode(&w);
        let mut json: Value = serde_json::from_str(&armazem::ler_ou_vazio(&gerado)).unwrap();
        assert_eq!(json["folders"].as_array().unwrap().len(), 3);
        json["settings"] = json!({ "editor.tabSize": 2 });
        armazem::gravar(&gerado, &json.to_string()).unwrap();
        salvar(&w, "Vai e Volta", &[api]).unwrap();
        let json: Value = serde_json::from_str(&armazem::ler_ou_vazio(&gerado)).unwrap();
        assert_eq!((json["folders"].as_array().unwrap().len(), json["settings"]["editor.tabSize"].as_i64()), (2, Some(2)));
        assert_eq!(importar_vscode(&gerado).unwrap().projetos.len(), 1, "a pasta da memória não volta como projeto");
    }
}
