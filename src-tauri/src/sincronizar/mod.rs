//! As branches principais: como está cada repositório em relação à principal do
//! remoto (`situacao`) e "Atualizar", que a traz para a branch em que ele está.
//! Com o `copia.rs` (a branch e a cópia do código de uma task), é onde o app escreve
//! no Git (o resto é `git.rs`, só leitura; os agentes de IA continuam proibidos).
//! Conferir só faz `git fetch`, que não toca em branch nem em arquivo seu; juntar, só
//! quando você clica.
//!
//! Os repositórios (`repositorios`) são a pasta aberta e os que estão **dentro**
//! dela: há quem abra como projeto uma pasta com vários clones. Num workspace,
//! isso vale para cada projeto dele.
//!
//! O que "Atualizar" faz em cada repositório:
//! 1. `git fetch` do remoto;
//! 2. nada novo na principal: fica como está;
//! 3. a branch não tem commits próprios (é o caso de quem está na principal): avança;
//! 4. tem commits próprios: `git merge` da principal nela. Deu conflito: desfaz com
//!    `git merge --abort` e conta quais arquivos.
//!
//! Nunca faz push, rebase, stash, reset nem troca de branch. Na dúvida (mudanças
//! não commitadas, merge pela metade, fora de uma branch), não mexe e diz por quê.

mod conferir;
mod repositorios;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Serialize;

use crate::andamento::{Andamento, Mudo};
use crate::erro::Resultado;
use crate::processo::sem_janela;
use crate::{armazem, git, regra, workspace};

pub use conferir::*;
use repositorios::repositorios;
pub(crate) use repositorios::repositorios_dentro;

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Situacao {
    /// Entraram commits da principal.
    Atualizado,
    /// Não havia nada novo.
    EmDia,
    /// Não mexeu: falta você resolver algo antes (`detalhe`).
    Pendente,
    /// Os dois lados mudaram os mesmos trechos: desfeito.
    Conflito,
    /// O Git não conseguiu (rede, acesso…).
    Falhou,
}

#[derive(Serialize, Clone, Debug)]
pub struct ProjetoAtualizado {
    pub nome: String,
    pub pasta: String,
    /// A branch em que o projeto está.
    pub branch: String,
    /// A principal usada, com o remoto (`origin/main`).
    pub principal: String,
    pub situacao: Situacao,
    /// Quantos commits entraram.
    pub commits: usize,
    pub detalhe: String,
    /// Os arquivos em conflito.
    pub arquivos: Vec<String>,
}

/// Atualiza os repositórios pedidos (`quais`: as pastas; vazio, todos os da pasta
/// aberta). Só vale o que `repositorios` acha nela: o pedido pode vir de outro PC.
/// Um que falha não impede os outros.
pub fn atualizar(aberta: &Path, quais: &[String], andamento: &dyn Andamento) -> Resultado<Vec<ProjetoAtualizado>> {
    let pastas: Vec<PathBuf> = repositorios(aberta).into_iter().map(|a| a.pasta).filter(|p| quais.is_empty() || quais.contains(&p.display().to_string())).collect();
    if pastas.is_empty() {
        return Err(regra!("Não achei esse repositório na pasta aberta. Confira de novo."));
    }
    let mut feitos = Vec::new();
    for p in &pastas {
        if andamento.parou() {
            return Err(regra!("Você parou a atualização. Os projetos que já tinham sido atualizados continuam atualizados."));
        }
        let nome = workspace::nome(p);
        andamento.conta(format!("Atualizando {nome}"));
        let mut r = ProjetoAtualizado {
            nome,
            pasta: p.display().to_string(),
            branch: String::new(),
            principal: String::new(),
            situacao: Situacao::Pendente,
            commits: 0,
            detalhe: String::new(),
            arquivos: Vec::new(),
        };
        match um(p, &mut r, andamento) {
            Ok(situacao) => r.situacao = situacao,
            Err((situacao, detalhe)) => (r.situacao, r.detalhe) = (situacao, detalhe),
        }
        feitos.push(r);
    }
    if andamento.parou() {
        return Err(regra!("Você parou a atualização. Os projetos que já tinham sido atualizados continuam atualizados."));
    }
    Ok(feitos)
}

/// Por que não deu: o que mostrar e a mensagem.
type Motivo = (Situacao, String);

fn pendente(texto: impl Into<String>) -> Motivo {
    (Situacao::Pendente, texto.into())
}

const SEM_PASTA: &str = "A pasta não existe mais neste PC.";

const FORA_DO_GIT: &str = "A pasta não é um repositório Git.";

const SEM_REMOTO: &str = "O repositório não tem um remoto de onde buscar.";

const SEM_PRINCIPAL: &str = "Não achei a branch principal no remoto. Confira a branch base em Ajustes do projeto › Equipe.";

const COM_MUDANCAS: &str = "Há mudanças suas ainda sem commit. Faça o commit e tente de novo.";

/// A branch atual, se o repositório está em condição de receber a principal.
fn branch_para_atualizar(pasta: &Path) -> Result<String, Motivo> {
    let branch = git::branch_atual(pasta).ok_or_else(|| pendente("O repositório ainda não tem commits."))?;
    if branch == "HEAD" {
        return Err(pendente("O projeto não está em uma branch (HEAD solto). Troque para uma e tente de novo."));
    }
    // Um merge seu pela metade: mexer agora poderia desfazer o que você já resolveu.
    if git::existe(pasta, "MERGE_HEAD") {
        return Err(pendente("Há um merge pela metade neste projeto. Termine ou desfaça antes."));
    }
    Ok(branch)
}

/// De onde buscar: o `origin` ou, sem ele, o primeiro remoto.
fn remoto(pasta: &Path) -> Result<Option<String>, Motivo> {
    let lista = escrever(pasta, &["remote"], &Mudo).map_err(falhou)?;
    let nomes: Vec<&str> = lista.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    Ok(nomes.iter().find(|n| **n == "origin").or(nomes.first()).map(|n| n.to_string()))
}

fn um(pasta: &Path, r: &mut ProjetoAtualizado, andamento: &dyn Andamento) -> Result<Situacao, Motivo> {
    if !pasta.is_dir() {
        return Err(pendente(SEM_PASTA));
    }
    if !git::eh_repositorio(pasta) {
        return Err(pendente(FORA_DO_GIT));
    }
    r.branch = branch_para_atualizar(pasta)?;
    let remoto = remoto(pasta)?.ok_or_else(|| pendente(SEM_REMOTO))?;
    escrever(pasta, &["fetch", &remoto], andamento).map_err(falhou)?;

    r.principal = principal(pasta, &remoto).ok_or_else(|| pendente(SEM_PRINCIPAL))?;
    let alvo = format!("refs/remotes/{}", r.principal);

    r.commits = git::commits_entre(pasta, "HEAD", &alvo);
    if r.commits == 0 {
        return Ok(Situacao::EmDia);
    }
    // Daqui em diante mexe na cópia de trabalho. Sem PID: o Parar espera o merge
    // acabar, para não largar um pela metade.
    if git::eh_ancestral(pasta, "HEAD", &alvo) {
        // Só avançar é seguro com mudanças locais: se alguma atrapalha, o Git recusa inteiro.
        return match escrever(pasta, &["merge", "--ff-only", &alvo], &Mudo) {
            Ok(_) => Ok(Situacao::Atualizado),
            Err(_) if git::tem_mudancas(pasta) => Err(pendente("Há mudanças suas, ainda sem commit, em arquivos que a principal também mudou. Faça o commit e tente de novo.")),
            Err(e) => Err(falhou(e)),
        };
    }
    // Com mudanças sem commit, desfazer um merge com conflito poderia perdê-las.
    if git::tem_mudancas(pasta) {
        return Err(pendente(COM_MUDANCAS));
    }
    let Err(erro) = escrever(pasta, &["merge", "--ff", "--commit", "--no-squash", "--no-edit", &alvo], &Mudo) else {
        return Ok(Situacao::Atualizado);
    };
    r.arquivos = git::em_conflito(pasta);
    if git::existe(pasta, "MERGE_HEAD") {
        escrever(pasta, &["merge", "--abort"], &Mudo)
            .map_err(|e| (Situacao::Falhou, format!("O merge parou no meio e não consegui desfazer. No terminal do projeto, rode git merge --abort. {e}")))?;
    }
    if r.arquivos.is_empty() {
        return Err(falhou(erro));
    }
    Err((Situacao::Conflito, "A sua branch e a principal mudaram os mesmos trechos. Desfiz a tentativa: o projeto está como antes. Faça este merge no seu editor.".into()))
}

fn falhou(erro: crate::erro::Erro) -> Motivo {
    (Situacao::Falhou, erro.to_string())
}

/// A principal no remoto (`origin/main`): a branch base dos ajustes do projeto. Sem
/// ajustes, ou se ela não existe lá, a que o remoto diz ser a padrão; por fim, os
/// nomes de costume.
fn principal(pasta: &Path, remoto: &str) -> Option<String> {
    let base = armazem::arquivo_config(pasta).is_file().then(|| format!("{remoto}/{}", armazem::ler_config(pasta).branch_base.trim()));
    base.into_iter()
        .chain(git::padrao_do_remoto(pasta, remoto))
        .chain(["main", "master", "develop"].map(|b| format!("{remoto}/{b}")))
        .find(|b| git::existe(pasta, &format!("refs/remotes/{b}")))
}

/// Os únicos subcomandos que esta parte pode rodar.
const PERMITIDOS: &[&str] = &["remote", "fetch", "merge"];

/// Roda o Git sem fazer perguntas no terminal (não há um): sem credencial salva,
/// falha em vez de ficar esperando.
fn escrever(pasta: &Path, args: &[&str], andamento: &dyn Andamento) -> Resultado<String> {
    if !args.first().is_some_and(|s| PERMITIDOS.contains(s)) {
        return Err(regra!("O app não roda `git {}`.", args.join(" ")));
    }
    let mut cmd = Command::new("git");
    // O autostash guardaria as suas mudanças por conta própria: aqui, não.
    cmd.args(["-c", "merge.autoStash=false"]).args(args).current_dir(pasta).env("GIT_TERMINAL_PROMPT", "0").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let filho = sem_janela(&mut cmd).spawn().map_err(|e| regra!("Não consegui rodar o git: {e}"))?;
    andamento.iniciou(filho.id());
    let saida = filho.wait_with_output()?;
    let texto = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_string();
    if !saida.status.success() {
        // Alguns erros do merge saem na saída normal.
        let (erro, normal) = (texto(&saida.stderr), texto(&saida.stdout));
        return Err(regra!("git {} falhou: {}", args[0], if erro.is_empty() { normal } else { erro }));
    }
    Ok(texto(&saida.stdout))
}

#[cfg(test)]
mod testes;
