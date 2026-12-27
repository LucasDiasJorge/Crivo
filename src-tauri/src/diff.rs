//! O que mudou no código: a lista "Mudanças no código" da task
//! (`src/componentes/mudancas.ts`) e o diff no painel da direita
//! (`src/componentes/diff.ts`), desenhado pelo editor do VS Code (Monaco).
//!
//! Aqui só se lê: quais arquivos mudaram desde que a branch saiu da base (as
//! mesmas contas do Revisor, em `git.rs`) e o texto de um arquivo antes e depois.
//! Quem compara e pinta é o editor.
//!
//! O texto dos arquivos não passa pelo acesso remoto (`remoto.rs`): o código do
//! projeto não sai em HTTP. Os nomes e as contagens, sim.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::armazem;
use crate::erro::Resultado;
use crate::git::{self, git};
use crate::modelo::Task;
use crate::multiprojeto::{self, Membro};
use crate::regra;
use crate::workspace;

/// Uma pasta grande fora do `.gitignore` não pode travar a tela.
const MAX_ARQUIVOS: usize = 1000;
/// Na tela da task a lista vai junto de todo o resto: menos ainda.
const MAX_NA_TASK: usize = 400;
/// Acima disto o arquivo não abre no painel (nem tem as linhas contadas).
const MAX_BYTES: u64 = 2_000_000;

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Situacao {
    Novo,
    Alterado,
    Apagado,
}

/// Um arquivo mudado, para a lista do painel.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct ArquivoMudado {
    /// A pasta e o nome do projeto dele (uma task pode ter vários).
    pub projeto: String,
    pub projeto_nome: String,
    /// Relativo à pasta do projeto, com `/`.
    pub caminho: String,
    pub situacao: Situacao,
    /// Linhas que entraram e que saíram (0 em arquivo binário).
    pub mais: usize,
    pub menos: usize,
    /// Só na tela da task: uma execução do Desenvolvedor mudou este arquivo. Os outros
    /// foram você, ou já estavam assim.
    pub do_agente: bool,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct ListaDiff {
    pub arquivos: Vec<ArquivoMudado>,
    /// Quantos ficaram de fora por passar do limite.
    pub omitidos: usize,
}

/// Os dois lados de um arquivo. Com `aviso`, não há texto para comparar.
#[derive(Serialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ConteudoDiff {
    pub antes: String,
    pub depois: String,
    pub aviso: String,
}

/// Os projetos com código do que está aberto: os da task ou, sem task, o projeto
/// (num workspace, todos os dele).
fn projetos(pasta: &Path, task_id: Option<&str>) -> Resultado<Vec<Membro>> {
    let task = match task_id {
        Some(id) => armazem::ler_task(pasta, id)?,
        None => Task { projetos: workspace::ler(pasta).map(|w| w.projetos).unwrap_or_default(), ..Default::default() },
    };
    Ok(multiprojeto::membros(pasta, &task).into_iter().filter(|m| !m.so_memoria).collect())
}

/// Os arquivos que mudaram, em todos os projetos.
pub fn listar(pasta: &Path, task_id: Option<&str>) -> Resultado<ListaDiff> {
    let no_git: Vec<Membro> = projetos(pasta, task_id)?.into_iter().filter(|m| git::eh_repositorio(&m.pasta)).collect();
    if no_git.is_empty() {
        return Err(regra!("Nenhum projeto aberto é um repositório Git: não há diff para mostrar."));
    }
    let mut lista = ListaDiff::default();
    for m in &no_git {
        do_projeto(m, MAX_ARQUIVOS, &mut lista)?;
    }
    Ok(lista)
}

/// O que mudou em cada projeto da task, para a tela dela. `do_agente`: os arquivos que o
/// Desenvolvedor mudou (`voltar_atras::mudados_pelo_agente`). Um projeto fora do Git
/// fica de fora, sem erro.
pub fn da_task(membros: &[Membro], do_agente: &[PathBuf]) -> ListaDiff {
    let mut lista = ListaDiff::default();
    for m in membros.iter().filter(|m| !m.so_memoria && git::eh_repositorio(&m.pasta)) {
        let _ = do_projeto(m, MAX_NA_TASK, &mut lista);
    }
    let dele: HashSet<String> = do_agente.iter().map(|p| multiprojeto::normalizar(p)).collect();
    for a in &mut lista.arquivos {
        a.do_agente = dele.contains(&multiprojeto::normalizar(&Path::new(&a.projeto).join(&a.caminho)));
    }
    lista
}

impl ListaDiff {
    /// A mesma lista em texto, uma linha por arquivo: é o que um celular ou outro PC com
    /// um Crivo de antes sabe mostrar. `projeto`: a pasta de um só.
    pub fn em_texto(&self, projeto: &Path) -> String {
        let deste = projeto.display().to_string();
        let linha = |a: &ArquivoMudado| match a.situacao {
            Situacao::Novo => format!(" {} (novo)\n", a.caminho),
            Situacao::Apagado => format!(" {} (apagado)\n", a.caminho),
            Situacao::Alterado => format!(" {} | +{} -{}\n", a.caminho, a.mais, a.menos),
        };
        self.arquivos.iter().filter(|a| a.projeto == deste).map(linha).collect()
    }
}

fn do_projeto(m: &Membro, limite: usize, lista: &mut ListaDiff) -> Resultado<()> {
    let ponto = git::ponto_de_partida(&m.pasta, &m.config.branch_base);
    let fora = ":(exclude).memoria";
    // `-z`: nomes crus, sem aspas nem escapes. `--relative`: a partir da pasta do
    // projeto, que pode ser uma subpasta do repositório. `--raw` diz a situação de cada
    // arquivo e `--numstat`, as linhas: os dois num processo só.
    let saida = match git(&m.pasta, &["diff", "--no-renames", "--no-ext-diff", "--relative", "-z", "--raw", "--numstat", &ponto, "--", ".", fora]) {
        Ok(s) => s,
        Err(e) if git::existe(&m.pasta, "HEAD") => return Err(e),
        Err(_) => String::new(), // Sem nenhum commit ainda: todo arquivo é novo.
    };

    let mut linhas: HashMap<&str, (usize, usize)> = HashMap::new();
    let mut arquivos: Vec<(String, Situacao)> = Vec::new();
    let mut partes = saida.split('\0');
    while let Some(item) = partes.next() {
        if item.starts_with(':') {
            // ":100644 100644 1a2b3c4 0000000 M", e o caminho na parte seguinte.
            let Some(caminho) = partes.next() else { break };
            let situacao = match item.chars().next_back() {
                Some('A') => Situacao::Novo,
                Some('D') => Situacao::Apagado,
                _ => Situacao::Alterado,
            };
            arquivos.push((caminho.to_string(), situacao));
        } else {
            // "10\t2\tcaminho" (ou "-\t-\tcaminho" em arquivo binário).
            let mut campos = item.splitn(3, '\t');
            if let (Some(mais), Some(menos), Some(caminho)) = (campos.next(), campos.next(), campos.next()) {
                linhas.insert(caminho, (mais.parse().unwrap_or(0), menos.parse().unwrap_or(0)));
            }
        }
    }
    for novo in git::arquivos_novos(&m.pasta)? {
        match arquivos.iter_mut().find(|(caminho, _)| *caminho == novo) {
            // Saiu do Git, mas continua na pasta: mudou, não foi apagado.
            Some(ja) => ja.1 = Situacao::Alterado,
            None => arquivos.push((novo, Situacao::Novo)),
        }
    }
    arquivos.sort_by(|a, b| a.0.cmp(&b.0));

    for (caminho, situacao) in arquivos {
        if lista.arquivos.len() >= limite {
            lista.omitidos += 1;
            continue;
        }
        let (mais, menos) = linhas.get(caminho.as_str()).copied().unwrap_or_else(|| {
            // O Git ainda não conhece o arquivo: conta aqui.
            (no_disco(&m.pasta.join(&caminho)).map(|texto| texto.lines().count()).unwrap_or(0), 0)
        });
        lista.arquivos.push(ArquivoMudado { projeto: m.pasta.display().to_string(), projeto_nome: m.nome.clone(), caminho, situacao, mais, menos, do_agente: false });
    }
    Ok(())
}

/// O texto de um arquivo antes (no ponto em que a branch saiu da base) e agora.
pub fn ler(pasta: &Path, task_id: Option<&str>, projeto: &str, caminho: &str) -> Resultado<ConteudoDiff> {
    let alvo = PathBuf::from(projeto);
    let membro = projetos(pasta, task_id)?.into_iter().find(|m| m.pasta == alvo).ok_or_else(|| regra!("Este projeto não faz parte do que está aberto."))?;
    // Só o que está na lista: um caminho vindo da tela não pode ler outro arquivo do PC.
    if !git::arquivos_alterados(&membro.pasta, &membro.config.branch_base).iter().any(|a| a == caminho) {
        return Err(regra!("Este arquivo não tem mais mudanças: atualize o diff."));
    }
    let ponto = git::ponto_de_partida(&membro.pasta, &membro.config.branch_base);
    let objeto = format!("{ponto}:./{caminho}");
    let antes = match git(&membro.pasta, &["cat-file", "-s", &objeto]) {
        Err(_) => Ok(String::new()), // Não existia: o arquivo é novo.
        Ok(tamanho) if tamanho.trim().parse::<u64>().is_ok_and(|t| t > MAX_BYTES) => Err(GRANDE),
        Ok(_) => git(&membro.pasta, &["cat-file", "blob", &objeto]).map_err(|_| BINARIO).and_then(so_texto),
    };
    match (antes, no_disco(&membro.pasta.join(caminho))) {
        (Ok(antes), Ok(depois)) => Ok(ConteudoDiff { antes, depois, aviso: String::new() }),
        (Err(aviso), _) | (_, Err(aviso)) => Ok(ConteudoDiff { aviso: aviso.into(), ..Default::default() }),
    }
}

const GRANDE: &str = "Arquivo grande demais para abrir aqui: veja no seu editor.";
const BINARIO: &str = "Não é um arquivo de texto: não há linhas para comparar.";

/// Como o Git: um byte nulo no começo quer dizer binário.
fn so_texto(texto: String) -> Result<String, &'static str> {
    if texto.bytes().take(8000).any(|b| b == 0) {
        return Err(BINARIO);
    }
    Ok(texto)
}

/// O arquivo como está na pasta (`""` se foi apagado).
fn no_disco(arquivo: &Path) -> Result<String, &'static str> {
    // Sem seguir links: o Git guarda o destino do link, não o arquivo de lá.
    let Ok(dados) = std::fs::symlink_metadata(arquivo) else { return Ok(String::new()) };
    if dados.file_type().is_symlink() {
        return Ok(std::fs::read_link(arquivo).map(|destino| destino.display().to_string()).unwrap_or_default());
    }
    if !dados.is_file() {
        return Err(BINARIO); // Uma pasta: submódulo ou outro repositório.
    }
    if dados.len() > MAX_BYTES {
        return Err(GRANDE);
    }
    so_texto(std::fs::read(arquivo).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default())
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::process::Command;

    struct Repo(PathBuf);

    impl Drop for Repo {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    impl Repo {
        fn novo(nome: &str) -> Repo {
            let dir = std::env::temp_dir().join(format!("crivo-diff-{nome}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let r = Repo(dir);
            r.git(&["init", "-q", "-b", "main"]);
            r.git(&["config", "core.autocrlf", "false"]);
            r
        }
        fn git(&self, args: &[&str]) {
            let s = Command::new("git").args(["-c", "user.name=T", "-c", "user.email=t@exemplo.com"]).args(args).current_dir(&self.0).output().expect("git instalado");
            assert!(s.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&s.stderr));
        }
        fn escrever(&self, arquivo: &str, texto: impl AsRef<[u8]>) {
            let p = self.0.join(arquivo);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, texto).unwrap();
        }
        fn commitar(&self) {
            self.git(&["add", "-A"]);
            self.git(&["commit", "-q", "-m", "x"]);
        }
    }

    fn resumo(l: &ListaDiff) -> Vec<(&str, Situacao, usize, usize)> {
        l.arquivos.iter().map(|a| (a.caminho.as_str(), a.situacao, a.mais, a.menos)).collect()
    }

    #[test]
    fn junta_o_commitado_o_que_falta_commitar_e_os_novos() {
        let r = Repo::novo("lista");
        r.escrever("a.txt", "um\ndois\n");
        r.escrever("sai.txt", "x\n");
        r.escrever("igual.txt", "x\n");
        r.commitar();
        r.git(&["checkout", "-q", "-b", "feat"]);
        r.escrever("a.txt", "um\ntrês\n");
        r.commitar();
        std::fs::remove_file(r.0.join("sai.txt")).unwrap();
        r.escrever("src/ação nova.rs", "1\n2\n3\n");
        r.escrever(".memoria/x.md", "fica de fora");

        let l = listar(&r.0, None).unwrap();
        assert_eq!(resumo(&l), [("a.txt", Situacao::Alterado, 1, 1), ("sai.txt", Situacao::Apagado, 0, 1), ("src/ação nova.rs", Situacao::Novo, 3, 0)]);

        let p = r.0.display().to_string();
        assert_eq!(ler(&r.0, None, &p, "a.txt").unwrap(), ConteudoDiff { antes: "um\ndois\n".into(), depois: "um\ntrês\n".into(), aviso: String::new() });
        assert_eq!(ler(&r.0, None, &p, "sai.txt").unwrap().depois, "");
        let novo = ler(&r.0, None, &p, "src/ação nova.rs").unwrap();
        assert_eq!((novo.antes.as_str(), novo.depois.as_str()), ("", "1\n2\n3\n"));
    }

    fn membro(pasta: &Path) -> Membro {
        multiprojeto::membros(pasta, &Default::default()).remove(0)
    }

    #[test]
    fn a_task_ve_todos_os_projetos_e_o_que_e_do_agente() {
        let (a, b) = (Repo::novo("task-a"), Repo::novo("task-b"));
        for r in [&a, &b] {
            r.escrever("x.txt", "1\n");
            r.commitar();
        }
        a.escrever("x.txt", "2\n");
        a.escrever("meu.md", "m\n");
        b.escrever("img.png", [0u8, 159, 146, 150]);
        let sem_commit = Repo::novo("task-c");
        sem_commit.escrever("y.txt", "1\n");
        let membros: Vec<Membro> = [&a, &b, &sem_commit].into_iter().map(|r| membro(&r.0)).collect();
        let l = da_task(&membros, &[a.0.join("x.txt"), b.0.join("img.png")]);
        let quais: Vec<_> = l.arquivos.iter().map(|x| (x.caminho.as_str(), x.situacao, x.do_agente)).collect();
        assert_eq!(quais, [("meu.md", Situacao::Novo, false), ("x.txt", Situacao::Alterado, true), ("img.png", Situacao::Novo, true), ("y.txt", Situacao::Novo, false)]);
        assert_eq!(l.em_texto(&a.0), " meu.md (novo)\n x.txt | +1 -1\n");
        assert_eq!(l.em_texto(&sem_commit.0), " y.txt (novo)\n");
    }

    #[test]
    fn so_le_o_que_esta_no_diff() {
        let r = Repo::novo("limites");
        r.escrever("igual.txt", "x\n");
        r.commitar();
        let p = r.0.display().to_string();
        for caminho in ["igual.txt", "../fora.txt", "/etc/passwd", ""] {
            assert!(ler(&r.0, None, &p, caminho).is_err(), "leu {caminho:?}");
        }
        assert!(ler(&r.0, None, "/outra/pasta", "igual.txt").is_err());
    }

    #[test]
    fn binario_vira_aviso() {
        let r = Repo::novo("binario");
        r.escrever("a.txt", "x");
        r.commitar();
        r.escrever("foto.png", [0x89, b'P', 0, 1]);
        assert_eq!(resumo(&listar(&r.0, None).unwrap()), [("foto.png", Situacao::Novo, 0, 0)]);
        assert_eq!(ler(&r.0, None, &r.0.display().to_string(), "foto.png").unwrap().aviso, BINARIO);
    }

    #[test]
    fn projeto_numa_subpasta_do_repositorio() {
        let r = Repo::novo("subpasta");
        r.escrever("web/a.txt", "antes\n");
        r.escrever("api/b.txt", "antes\n");
        r.commitar();
        r.escrever("web/a.txt", "depois\n");
        r.escrever("api/b.txt", "depois\n");
        let web = r.0.join("web");
        assert_eq!(resumo(&listar(&web, None).unwrap()), [("a.txt", Situacao::Alterado, 1, 1)]);
        assert_eq!(ler(&web, None, &web.display().to_string(), "a.txt").unwrap().antes, "antes\n");
    }

    #[test]
    fn fora_do_git_diz_o_motivo() {
        let dir = std::env::temp_dir().join(format!("crivo-diff-solto-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(listar(&dir, None).unwrap_err().to_string().contains("repositório Git"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
