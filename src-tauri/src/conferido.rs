//! Para qual código cada conferência vale. A verificação, a revisão e o QA falam do
//! código que viram, e não do que veio depois.
//!
//! Do Desenvolvedor o app sabe, porque é ele quem chama (`Task::codigo_alterado_em`).
//! Do que **você** muda no editor, não. Por isso o app anota, em cada conferência, um
//! resumo do conteúdo de cada arquivo que a task mudou (e o commit de onde ela partiu,
//! para ver o que entrar já commitado), e o gate compara com o que está na pasta agora. Comparar o conteúdo, e não a data, tem duas vantagens: um
//! commit não é uma mudança, e desfazer a mudança devolve a validade.
//!
//! Fica em `.memoria/tasks/<id>/conferido.json`. São só resumos: nenhum código é
//! copiado. Sem a anotação (task antiga, projeto fora do Git), vale a data.
//!
//! **O que muda enquanto a conferência roda.** Os testes e o projeto no ar também
//! criam e mudam arquivos (um relatório, um banco de teste, um arquivo de tipos). Se
//! isso travasse o gate, ele pediria para rodar de novo para sempre. Então:
//! - o que muda **depois** dela trava;
//! - o que muda **durante** a verificação ou o QA só avisa, porque pode ter sido você;
//! - um arquivo novo, ou um que já tinha mudado na vez anterior, é coisa dos próprios
//!   testes: nem avisa, e as outras conferências seguem valendo.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::armazem;
use crate::erro::Resultado;
use crate::gates::{Conferencia, Mudancas};
use crate::git;
use crate::modelo::Task;
use crate::multiprojeto::{self, Membro};

const ARQUIVO: &str = "conferido.json";

/// Uma pasta grande fora do `.gitignore` não pode travar a tela: com mais arquivos
/// que isto, vale a data.
const MAX_ARQUIVOS: usize = 2000;

/// Um arquivo maior que isto não é lido: valem o tamanho e a data dele.
const MAX_BYTES: u64 = 1_000_000;

/// O código de um projeto num instante: o commit de onde a task partiu e o que estava
/// diferente dele.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Foto {
    ponto: String,
    /// Arquivo → resumo do conteúdo (`""` = não está na pasta).
    arquivos: BTreeMap<String, String>,
}
/// Projeto da task (veja `chave`) → a foto dele.
type Fotos = BTreeMap<String, Foto>;

/// O código que uma conferência viu.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
struct Registro {
    /// A data da conferência: a anotação de uma não serve para outra.
    em: String,
    projetos: Fotos,
    /// O que mudou enquanto ela rodava, e se é para avisar.
    durante: BTreeMap<String, bool>,
}

type Registros = BTreeMap<Conferencia, Registro>;

/// O código no começo de uma conferência (`None`: arquivos demais para comparar).
pub struct Antes(Option<Fotos>);

pub fn antes(membros: &[Membro]) -> Antes {
    Antes(fotografar(membros))
}

impl Antes {
    /// A conferência terminou: anota para qual código ela vale. Chame depois de pôr o
    /// resultado na `task`, porque a data dele vai junto.
    pub fn guardar(self, membros: &[Membro], task: &Task, qual: Conferencia) {
        let projeto = &membros[0].pasta;
        let mut registros = ler(projeto, &task.id);
        match self.0.and_then(|antes| registrar(antes, membros, task, qual, &mut registros)) {
            Some(novo) => registros.insert(qual, novo),
            None => registros.remove(&qual),
        };
        // Sem a anotação, vale a data: falhar aqui não pode derrubar a conferência.
        let _ = gravar(projeto, &task.id, &registros);
    }
}

fn registrar(antes: Fotos, membros: &[Membro], task: &Task, qual: Conferencia, outros: &mut Registros) -> Option<Registro> {
    let em = data_de(qual, task)?.to_string();
    if qual == Conferencia::Revisao {
        // O Revisor só lê: o que mudou durante a revisão foi você, e ele não viu.
        return Some(Registro { em, projetos: antes, durante: BTreeMap::new() });
    }
    let depois = fotografar(membros)?;
    let mut durante = BTreeMap::new();
    for m in membros.iter().filter(|m| !m.so_memoria) {
        let chave = chave(m);
        let (a, d) = (antes.get(&chave)?, depois.get(&chave)?);
        let novos = git::arquivos_novos(&m.pasta).unwrap_or_default();
        for arquivo in diferencas(&m.pasta, a, d) {
            let nome = nome_na_tela(membros, m, &arquivo);
            let dos_testes = (!a.arquivos.contains_key(&arquivo) && novos.contains(&arquivo)) || outros.values().any(|r| r.durante.contains_key(&nome));
            if dos_testes {
                for outro in outros.values_mut() {
                    acompanhar(outro.projetos.entry(chave.clone()).or_default(), &arquivo, a, d);
                }
            }
            durante.insert(nome, !dos_testes);
        }
    }
    Some(Registro { em, projetos: depois, durante })
}

/// Se a foto ainda valia para este arquivo, continua valendo depois que ele mudou.
fn acompanhar(foto: &mut Foto, arquivo: &str, antes: &Foto, depois: &Foto) {
    if foto.arquivos.get(arquivo) != antes.arquivos.get(arquivo) {
        return;
    }
    match depois.arquivos.get(arquivo) {
        Some(resumo) => foto.arquivos.insert(arquivo.to_string(), resumo.clone()),
        None => foto.arquivos.remove(arquivo),
    };
}

/// O que mudou no código desde cada conferência da task. Fica de fora aquela em que
/// não há com o que comparar: nela vale a data.
pub fn mudancas(membros: &[Membro], task: &Task) -> BTreeMap<Conferencia, Mudancas> {
    let registros = ler(&membros[0].pasta, &task.id);
    if registros.is_empty() {
        return BTreeMap::new();
    }
    let Some(agora) = fotografar(membros) else { return BTreeMap::new() };
    let com_codigo: Vec<&Membro> = membros.iter().filter(|m| !m.so_memoria).collect();
    let sem_git = com_codigo.iter().any(|m| !git::eh_repositorio(&m.pasta));
    let vazia = Foto::default();
    let da = |qual: Conferencia, r: Registro| {
        let depois: Vec<String> = com_codigo
            .iter()
            .flat_map(|m| {
                let chave = chave(m);
                let (a, d) = (r.projetos.get(&chave).unwrap_or(&vazia), agora.get(&chave).unwrap_or(&vazia));
                // O Revisor lê o diff da task: o que veio da branch principal não é dele.
                let interessa = |arquivo: &String| qual != Conferencia::Revisao || a.arquivos.contains_key(arquivo) || d.arquivos.contains_key(arquivo);
                diferencas(&m.pasta, a, d).into_iter().filter(interessa).map(|arquivo| nome_na_tela(membros, m, &arquivo)).collect::<Vec<_>>()
            })
            .collect();
        // Fora do Git não dá para ver o que mudou: sem nada nos outros, vale a data.
        if depois.is_empty() && sem_git {
            return None;
        }
        Some(Mudancas { depois, durante: r.durante.into_iter().filter(|(_, avisar)| *avisar).map(|(nome, _)| nome).collect() })
    };
    registros
        .into_iter()
        .filter(|(qual, r)| data_de(*qual, task) == Some(r.em.as_str()))
        .filter_map(|(qual, r)| Some((qual, da(qual, r)?)))
        .collect()
}

/// A data da última conferência deste tipo na task.
fn data_de(qual: Conferencia, task: &Task) -> Option<&str> {
    match qual {
        Conferencia::Verificacao => task.verificacao.as_ref().map(|v| v.em.as_str()),
        Conferencia::Revisao => task.revisoes.last().map(|r| r.em.as_str()),
        Conferencia::Qa => task.qa.last().map(|r| r.em.as_str()),
    }
}

// ---------------------------------------------------------------------------
// As fotos
// ---------------------------------------------------------------------------

/// O código de agora em cada projeto da task. `None`: arquivos demais para olhar.
fn fotografar(membros: &[Membro]) -> Option<Fotos> {
    let de_um = |m: &Membro| {
        if !git::eh_repositorio(&m.pasta) {
            return Some(Foto::default());
        }
        let base = &m.config.branch_base;
        let arquivos = git::arquivos_alterados(&m.pasta, base);
        if arquivos.len() > MAX_ARQUIVOS {
            return None;
        }
        let com_resumo = |arquivo: String| {
            let resumo = resumir(&m.pasta.join(&arquivo));
            (arquivo, resumo)
        };
        Some(Foto { ponto: git::ponto_de_partida(&m.pasta, base), arquivos: arquivos.into_iter().map(com_resumo).collect() })
    };
    git::sem_repetir(|| membros.iter().filter(|m| !m.so_memoria).map(|m| Some((chave(m), de_um(m)?))).collect())
}

/// Os arquivos que não estão como em `antes`.
fn diferencas(pasta: &Path, antes: &Foto, agora: &Foto) -> Vec<String> {
    // Um que saiu do diff (você fez commit na branch base, ou desfez a mudança) é lido
    // da pasta: só conta se o conteúdo é outro.
    let mudou = |arquivo: &str, resumo: &str| match agora.arquivos.get(arquivo) {
        Some(atual) => atual != resumo,
        None => resumir(&pasta.join(arquivo)) != resumo,
    };
    let mut lista: Vec<String> = antes.arquivos.iter().filter(|(arquivo, resumo)| mudou(arquivo, resumo)).map(|(arquivo, _)| arquivo.clone()).collect();
    // Um que não está na foto estava como no ponto de partida dela. Se o ponto andou (um
    // merge da principal, um commit direto na base), é com o antigo que se compara.
    // (A anotação é um arquivo do projeto: o que ela diz não pode virar uma opção do Git.)
    let andou = antes.ponto != agora.ponto && !antes.ponto.starts_with('-');
    let desde_o_antigo = if andou { git::arquivos_desde(pasta, &antes.ponto).ok() } else { None };
    let fora_da_foto = desde_o_antigo.unwrap_or_else(|| agora.arquivos.keys().cloned().collect());
    lista.extend(fora_da_foto.into_iter().filter(|arquivo| !antes.arquivos.contains_key(arquivo)));
    lista.sort();
    lista
}

/// O conteúdo de um arquivo em poucas letras (`""` se ele não existe).
fn resumir(arquivo: &Path) -> String {
    let Ok(dados) = std::fs::symlink_metadata(arquivo) else { return String::new() };
    if dados.file_type().is_symlink() {
        // O Git guarda o destino do link, não o arquivo de lá.
        return std::fs::read_link(arquivo).map(|destino| format!("link {}", destino.display())).unwrap_or_default();
    }
    if !dados.is_file() {
        return "pasta".into(); // submódulo ou outro repositório
    }
    let conteudo = if dados.len() <= MAX_BYTES { std::fs::read(arquivo).ok() } else { None };
    let Some(mut conteudo) = conteudo else {
        // Grande demais, ou aberto por um programa que não deixa ler.
        let data = dados.modified().ok().and_then(|m| m.duration_since(UNIX_EPOCH).ok()).unwrap_or_default();
        return format!("{} {}", dados.len(), data.as_millis());
    };
    // O Git pode trocar os fins de linha ao trocar de branch: não é uma mudança.
    conteudo.retain(|b| *b != b'\r');
    Sha256::digest(&conteudo).iter().take(16).map(|b| format!("{b:02x}")).collect()
}

/// O projeto dentro da anotação. O principal não leva o caminho: a pasta dele pode
/// mudar de lugar, com a `.memoria` junto.
fn chave(m: &Membro) -> String {
    if m.principal {
        ".".into()
    } else {
        multiprojeto::normalizar(&m.pasta)
    }
}

/// Com mais de um projeto, o arquivo leva o nome do dele.
fn nome_na_tela(membros: &[Membro], m: &Membro, arquivo: &str) -> String {
    if membros.len() > 1 {
        format!("{}: {}", m.nome, arquivo)
    } else {
        arquivo.to_string()
    }
}

fn ler(projeto: &Path, id: &str) -> Registros {
    armazem::pasta_task(projeto, id).ok().and_then(|p| serde_json::from_str(&armazem::ler_ou_vazio(&p.join(ARQUIVO))).ok()).unwrap_or_default()
}

fn gravar(projeto: &Path, id: &str, registros: &Registros) -> Resultado<()> {
    armazem::gravar(&armazem::pasta_task(projeto, id)?.join(ARQUIVO), &serde_json::to_string(registros)?)
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::modelo::{ProjetoDaTask, Revisao, RodadaQa, Verificacao};
    use std::path::PathBuf;
    use Conferencia::{Qa, Revisao as Review, Verificacao as Testes};

    /// Um projeto no Git, já na branch da task, com dois arquivos vindos da `main`.
    struct Repo(PathBuf);

    impl Drop for Repo {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    impl Repo {
        fn sem_git(nome: &str) -> Self {
            let pasta = std::env::temp_dir().join(format!("crivo-conferido-{nome}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&pasta);
            std::fs::create_dir_all(&pasta).unwrap();
            let r = Repo(pasta);
            r.escrever("a.txt", "a\n");
            r.escrever("b.txt", "b\n");
            r
        }
        fn novo(nome: &str) -> Self {
            let r = Self::sem_git(nome);
            r.git(&["init", "-q", "-b", "main"]);
            r.commit("base");
            r.git(&["checkout", "-q", "-b", "tarefa"]);
            r
        }
        fn git(&self, args: &[&str]) {
            let s = std::process::Command::new("git").args(["-c", "user.name=T", "-c", "user.email=t@exemplo.com"]).args(args).current_dir(&self.0).output().unwrap();
            assert!(s.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&s.stderr));
        }
        fn commit(&self, texto: &str) {
            self.git(&["add", "-A"]);
            self.git(&["commit", "-q", "-m", texto]);
        }
        fn escrever(&self, arquivo: &str, texto: &str) {
            let caminho = self.0.join(arquivo);
            std::fs::create_dir_all(caminho.parent().unwrap()).unwrap();
            std::fs::write(caminho, texto).unwrap();
        }
        fn apagar(&self, arquivo: &str) {
            std::fs::remove_file(self.0.join(arquivo)).unwrap();
        }
    }

    fn task_com(outros: &[&Repo]) -> Task {
        Task { id: "001-t".into(), projetos: outros.iter().map(|r| ProjetoDaTask { pasta: r.0.display().to_string(), papel: String::new() }).collect(), ..Default::default() }
    }

    /// Faz uma conferência na task. O que `mexer` muda acontece enquanto ela roda.
    fn conferir(pasta: &Path, task: &mut Task, qual: Conferencia, mexer: impl FnOnce()) {
        let membros = multiprojeto::membros(pasta, task);
        let antes = antes(&membros);
        mexer();
        let em = format!("rodada {}", task.qa.len() + task.revisoes.len() + task.verificacao.as_ref().map_or(0, |v| v.duracao_ms as usize + 1));
        match qual {
            Testes => task.verificacao = Some(Verificacao { ok: true, em, duracao_ms: task.verificacao.as_ref().map_or(0, |v| v.duracao_ms + 1), ..Default::default() }),
            Review => task.revisoes.push(Revisao { rodada: 1, em, nota: 9.0, resumo: String::new(), achados: vec![] }),
            Qa => task.qa.push(RodadaQa { rodada: 1, em, resultados: vec![] }),
        }
        antes.guardar(&membros, task, qual);
    }

    fn ver(pasta: &Path, task: &Task, qual: Conferencia) -> Mudancas {
        mudancas(&multiprojeto::membros(pasta, task), task).remove(&qual).expect("deveria ter com o que comparar")
    }
    fn depois(pasta: &Path, task: &Task, qual: Conferencia) -> Vec<String> {
        ver(pasta, task, qual).depois
    }

    #[test]
    fn mudar_depois_conta_e_desfazer_devolve_a_validade() {
        let r = Repo::novo("depois");
        let mut t = task_com(&[]);
        r.escrever("a.txt", "da task\n");
        conferir(&r.0, &mut t, Testes, || {});
        let agora = || depois(&r.0, &t, Testes);
        assert!(agora().is_empty());

        r.escrever("a.txt", "quebrado\n");
        assert_eq!(agora(), ["a.txt"]);
        r.escrever("a.txt", "da task\r\n");
        assert!(agora().is_empty(), "o fim de linha não é uma mudança");
        r.escrever("b.txt", "outro\n");
        assert_eq!(agora(), ["b.txt"], "um arquivo que a task ainda não tinha mudado");
        r.escrever("b.txt", "b\n");
        r.escrever("novo.txt", "x\n");
        assert_eq!(agora(), ["novo.txt"]);
        r.apagar("novo.txt");
        r.apagar("a.txt");
        assert_eq!(agora(), ["a.txt"]);
        r.escrever("a.txt", "da task\n");
        assert!(agora().is_empty());
    }

    #[test]
    fn commit_nao_e_uma_mudanca() {
        let r = Repo::novo("commit");
        let mut t = task_com(&[]);
        r.escrever("a.txt", "da task\n");
        r.escrever("novo.txt", "x\n");
        r.apagar("b.txt");
        conferir(&r.0, &mut t, Testes, || {});
        r.commit("na branch da task");
        assert!(depois(&r.0, &t, Testes).is_empty());
        // Direto na base, o arquivo sai do diff: o que vale é o conteúdo da pasta.
        r.git(&["checkout", "-q", "main"]);
        r.git(&["merge", "-q", "tarefa"]);
        assert!(git::arquivos_alterados(&r.0, "main").is_empty());
        assert!(depois(&r.0, &t, Testes).is_empty());
        r.escrever("novo.txt", "y\n");
        assert_eq!(depois(&r.0, &t, Testes), ["novo.txt"]);
    }

    #[test]
    fn o_que_entra_ja_commitado_tambem_conta() {
        let r = Repo::novo("commitado");
        let mut t = task_com(&[]);
        r.escrever("a.txt", "da task\n");
        r.commit("na branch da task");
        for qual in [Testes, Review, Qa] {
            conferir(&r.0, &mut t, qual, || {});
        }
        // A principal andou, e você a juntou na branch da task.
        r.git(&["checkout", "-q", "main"]);
        r.escrever("b.txt", "de outra pessoa\n");
        r.commit("de outra pessoa");
        r.git(&["checkout", "-q", "tarefa"]);
        r.git(&["merge", "-q", "--no-edit", "main"]);
        assert_eq!(git::arquivos_alterados(&r.0, "main"), ["a.txt"], "o diff da task segue só com o que é dela");
        assert_eq!(depois(&r.0, &t, Testes), ["b.txt"]);
        assert_eq!(depois(&r.0, &t, Qa), ["b.txt"]);
        assert!(depois(&r.0, &t, Review).is_empty(), "o Revisor só lê o que é da task");

        // Sem branch da task: a mudança commitada direto na base não aparece no diff.
        r.git(&["checkout", "-q", "main"]);
        conferir(&r.0, &mut t, Testes, || {});
        r.escrever("b.txt", "quebrado\n");
        r.commit("direto na base");
        assert!(git::arquivos_alterados(&r.0, "main").is_empty());
        assert_eq!(depois(&r.0, &t, Testes), ["b.txt"]);
        r.escrever("b.txt", "de outra pessoa\n");
        assert!(depois(&r.0, &t, Testes).is_empty(), "de volta ao que os testes viram");
    }

    #[test]
    fn a_anotacao_nao_vira_uma_opcao_do_git() {
        let r = Repo::novo("opcao");
        let mut t = task_com(&[]);
        conferir(&r.0, &mut t, Testes, || {});
        let anotacao = armazem::pasta_task(&r.0, &t.id).unwrap().join(ARQUIVO);
        let mut registros = ler(&r.0, &t.id);
        registros.get_mut(&Testes).unwrap().projetos.get_mut(".").unwrap().ponto = "--output=vazou.txt".into();
        std::fs::write(&anotacao, serde_json::to_string(&registros).unwrap()).unwrap();
        r.escrever("a.txt", "outro\n");
        assert_eq!(depois(&r.0, &t, Testes), ["a.txt"]);
        assert!(!r.0.join("vazou.txt").exists());
    }

    #[test]
    fn nome_com_acento_e_projeto_em_subpasta() {
        let r = Repo::novo("subpasta");
        r.escrever("app/ação.txt", "1\n");
        r.escrever("fora.txt", "1\n");
        r.commit("x");
        let app = r.0.join("app");
        let mut t = task_com(&[]);
        conferir(&app, &mut t, Testes, || {});
        r.escrever("app/ação.txt", "2\n");
        r.escrever("app/situação.txt", "2\n");
        r.escrever("fora.txt", "2\n");
        assert_eq!(depois(&app, &t, Testes), ["ação.txt", "situação.txt"], "só o que é do projeto, a partir da pasta dele");
    }

    #[test]
    fn o_que_os_testes_mexem_nao_prende_o_gate_para_sempre() {
        let r = Repo::novo("gerados");
        let mut t = task_com(&[]);
        let mut n = 0;
        // Um relatório que o Git não ignora e um arquivo de tipos que muda a cada vez.
        let mut gerar = || {
            n += 1;
            r.escrever("relatorio.txt", &format!("{n}\n"));
            r.escrever("b.txt", &format!("gerado {n}\n"));
        };
        conferir(&r.0, &mut t, Testes, &mut gerar);
        assert_eq!(ver(&r.0, &t, Testes), Mudancas { depois: vec![], durante: vec!["b.txt".into()] }, "avisa do que já existia: podia ter sido você");
        conferir(&r.0, &mut t, Qa, &mut gerar);
        assert_eq!(ver(&r.0, &t, Qa), Mudancas::default(), "mudou de novo: é coisa dos testes");
        assert_eq!(depois(&r.0, &t, Testes), [""; 0], "e a verificação segue valendo");
        for qual in [Testes, Qa, Testes] {
            conferir(&r.0, &mut t, qual, &mut gerar);
            assert_eq!((ver(&r.0, &t, Testes), ver(&r.0, &t, Qa)), (Mudancas::default(), Mudancas::default()));
        }
        r.escrever("b.txt", "fora de qualquer conferência\n");
        assert_eq!((depois(&r.0, &t, Testes), depois(&r.0, &t, Qa)), (vec!["b.txt".to_string()], vec!["b.txt".to_string()]));
    }

    #[test]
    fn mudar_durante_uma_avisa_nela_e_derruba_as_outras() {
        let r = Repo::novo("durante");
        let mut t = task_com(&[]);
        conferir(&r.0, &mut t, Qa, || {});
        conferir(&r.0, &mut t, Testes, || r.escrever("a.txt", "você, enquanto os testes rodavam\n"));
        assert_eq!(ver(&r.0, &t, Testes), Mudancas { depois: vec![], durante: vec!["a.txt".into()] });
        assert_eq!(depois(&r.0, &t, Qa), ["a.txt"]);
        // A revisão só lê: ela não viu o que mudou no meio.
        conferir(&r.0, &mut t, Review, || r.escrever("b.txt", "você, durante a revisão\n"));
        assert_eq!(ver(&r.0, &t, Review), Mudancas { depois: vec!["b.txt".into()], durante: vec![] });
        assert_eq!(depois(&r.0, &t, Testes), ["b.txt"]);
    }

    #[test]
    fn sem_anotacao_ou_sem_git_vale_a_data() {
        let r = Repo::novo("data");
        let mut t = task_com(&[]);
        let compara = |pasta: &Path, t: &Task| mudancas(&multiprojeto::membros(pasta, t), t).contains_key(&Testes);
        assert!(!compara(&r.0, &t), "ainda não houve conferência");
        conferir(&r.0, &mut t, Testes, || {});
        assert!(compara(&r.0, &t));
        t.verificacao.as_mut().unwrap().em = "outra, de um Crivo antigo".into();
        assert!(!compara(&r.0, &t), "a anotação de uma não serve para outra");

        let s = Repo::sem_git("sem-git");
        let mut t = task_com(&[]);
        conferir(&s.0, &mut t, Testes, || {});
        s.escrever("a.txt", "outro\n");
        assert!(!compara(&s.0, &t));
    }

    #[test]
    fn com_mais_de_um_projeto_o_arquivo_leva_o_nome_do_dele() {
        let (web, api, solto) = (Repo::novo("web"), Repo::novo("api"), Repo::sem_git("solto"));
        let mut t = task_com(&[&api]);
        conferir(&web.0, &mut t, Testes, || {});
        api.escrever("a.txt", "outro\n");
        let nome = crate::workspace::nome(&api.0);
        assert_eq!(depois(&web.0, &t, Testes), [format!("{nome}: a.txt")]);
        // Um dos projetos fora do Git: o que se vê nos outros conta; sem nada, vale a data.
        t.projetos.push(ProjetoDaTask { pasta: solto.0.display().to_string(), papel: String::new() });
        assert_eq!(depois(&web.0, &t, Testes).len(), 1);
        api.escrever("a.txt", "a\n");
        assert!(mudancas(&multiprojeto::membros(&web.0, &t), &t).is_empty());
    }

    #[test]
    fn arquivo_grande_vale_pelo_tamanho_e_pela_data() {
        let r = Repo::novo("grande");
        let mut t = task_com(&[]);
        r.escrever("grande.bin", &"x".repeat(MAX_BYTES as usize + 1));
        conferir(&r.0, &mut t, Testes, || {});
        assert!(depois(&r.0, &t, Testes).is_empty());
        r.escrever("grande.bin", &"x".repeat(MAX_BYTES as usize + 2));
        assert_eq!(depois(&r.0, &t, Testes), ["grande.bin"]);
    }
}
