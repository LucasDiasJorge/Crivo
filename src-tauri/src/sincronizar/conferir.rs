//! Como está cada repositório em relação à principal do remoto, sem mexer em nada dele.

use std::time::{Duration, Instant};

use super::repositorios::Achado;
use super::*;
use crate::processo::matar_arvore;

/// A cor do repositório no traço da barra de título e no painel.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Cor {
    /// Tem tudo o que há na principal.
    Verde,
    /// Há commits da principal para trazer, e dá para trazer por aqui.
    Amarelo,
    /// Falta você resolver algo (`detalhe`).
    Vermelho,
    /// Nada a comparar: fora do Git ou sem remoto.
    Cinza,
}

/// Um repositório em relação à principal do remoto.
#[derive(Serialize, Clone, Debug)]
pub struct SituacaoDoRepositorio {
    pub nome: String,
    pub pasta: String,
    /// O caminho a partir da pasta aberta, se ele está dentro dela (`""` se é ela).
    pub dentro: String,
    pub branch: String,
    pub principal: String,
    pub cor: Cor,
    /// Quantos commits da principal faltam aqui.
    pub atras: usize,
    pub detalhe: String,
}

/// Como está cada repositório da pasta. `buscar`: antes, pergunta ao remoto (senão,
/// vale o que veio na última busca).
pub fn situacao(aberta: &Path, buscar: bool) -> Vec<SituacaoDoRepositorio> {
    let achados = repositorios(aberta);
    let mut lista = Vec::with_capacity(achados.len());
    // De poucos em poucos: vários ao mesmo tempo, sem abrir dezenas de conexões.
    for grupo in achados.chunks(6) {
        std::thread::scope(|s| {
            let linhas: Vec<_> = grupo.iter().map(|a| s.spawn(move || conferir(a, buscar))).collect();
            lista.extend(linhas.into_iter().filter_map(|l| l.join().ok()));
        });
    }
    lista
}

fn conferir(a: &Achado, buscar: bool) -> SituacaoDoRepositorio {
    let mut s = SituacaoDoRepositorio {
        nome: workspace::nome(&a.pasta),
        pasta: a.pasta.display().to_string(),
        dentro: a.dentro.clone(),
        branch: String::new(),
        principal: String::new(),
        cor: Cor::Cinza,
        atras: 0,
        detalhe: String::new(),
    };
    match comparar(&a.pasta, &mut s, buscar) {
        Ok(cor) => s.cor = cor,
        Err((cor, detalhe)) => (s.cor, s.detalhe) = (cor, detalhe),
    }
    s
}

fn comparar(pasta: &Path, s: &mut SituacaoDoRepositorio, buscar: bool) -> Result<Cor, (Cor, String)> {
    let vermelho = |m: Motivo| (Cor::Vermelho, m.1);
    if !pasta.is_dir() {
        return Err(vermelho(pendente(SEM_PASTA)));
    }
    if !git::eh_repositorio(pasta) {
        return Err((Cor::Cinza, FORA_DO_GIT.into()));
    }
    s.branch = branch_para_atualizar(pasta).map_err(vermelho)?;
    let Some(remoto) = remoto(pasta).map_err(vermelho)? else { return Err((Cor::Cinza, SEM_REMOTO.into())) };
    let busca = if buscar { buscar_sem_perguntar(pasta, &remoto) } else { Ok(()) };
    // Sem a principal e sem ter conseguido buscar, o que explica é o erro da busca.
    s.principal = match (principal(pasta, &remoto), &busca) {
        (Some(p), _) => p,
        (None, Err(e)) => return Err((Cor::Vermelho, e.to_string())),
        (None, _) => return Err((Cor::Vermelho, SEM_PRINCIPAL.into())),
    };
    let alvo = format!("refs/remotes/{}", s.principal);
    s.atras = git::commits_entre(pasta, "HEAD", &alvo);
    if let Err(e) = busca {
        return Err((Cor::Vermelho, e.to_string()));
    }
    if s.atras == 0 {
        return Ok(Cor::Verde);
    }
    if !git::eh_ancestral(pasta, "HEAD", &alvo) && git::tem_mudancas(pasta) {
        return Err((Cor::Vermelho, COM_MUDANCAS.into()));
    }
    Ok(Cor::Amarelo)
}

/// Quanto esperar o remoto de um repositório ao conferir.
const ESPERA_DA_BUSCA: Duration = Duration::from_secs(25);

/// `git fetch` ao conferir: ninguém pediu, então não pode abrir janela de senha nem
/// ficar esperando. Sem credencial salva, falha.
fn buscar_sem_perguntar(pasta: &Path, remoto: &str) -> Resultado<()> {
    let mut cmd = Command::new("git");
    cmd.args(["fetch", "--quiet", remoto])
        .current_dir(pasta)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .env("GIT_ASKPASS", "")
        .env("SSH_ASKPASS_REQUIRE", "never")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut filho = sem_janela(&mut cmd).spawn().map_err(|e| regra!("Não consegui rodar o git: {e}"))?;
    let inicio = Instant::now();
    while filho.try_wait()?.is_none() {
        if inicio.elapsed() > ESPERA_DA_BUSCA {
            matar_arvore(filho.id());
            let _ = filho.wait();
            return Err(regra!("O remoto demorou demais para responder."));
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    let saida = filho.wait_with_output()?;
    if saida.status.success() {
        return Ok(());
    }
    Err(regra!("git {} falhou: {}", "fetch", String::from_utf8_lossy(&saida.stderr).trim()))
}
