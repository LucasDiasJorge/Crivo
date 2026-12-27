//! O início: como estava cada arquivo antes de o Desenvolvedor tocar nele pela primeira vez.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::*;

/// Os arquivos que uma execução mudou e nenhuma antes dela tinha mudado, com o retrato de
/// antes. O início de uma task é uma lista destes, da primeira execução à última.
#[derive(Serialize, Deserialize, Clone, Debug)]
struct Inicial {
    /// Os objetos do retrato, dentro de `voltar/` (`1766812345678/0`).
    objetos: String,
    repo: Guardado,
}

const INICIO: &str = "inicio.json";

/// O início que "Reiniciar" usou, para o caso de você desfazer o reinício.
const INICIO_DE_ANTES: &str = "inicio-de-antes.json";

fn ler_inicio(projeto: &Path, id: &str, arquivo: &str) -> Vec<Inicial> {
    pasta(projeto, id).ok().and_then(|p| serde_json::from_str(&armazem::ler_ou_vazio(&p.join(arquivo))).ok()).unwrap_or_default()
}

/// Guarda de onde cada arquivo partiu, se nenhuma execução anterior tinha mexido nele.
/// Devolve as pastas dos retratos que o início usa.
pub(super) fn acrescentar(projeto: &Path, id: &str, retrato: &str, repos: &[Guardado], primeira: bool) -> Resultado<HashSet<String>> {
    let mut inicio = ler_inicio(projeto, id, INICIO);
    // Sem o começo, não há início: uma task de antes desta função só tem o último ponto.
    if primeira || !inicio.is_empty() {
        for (i, g) in repos.iter().enumerate() {
            let ja: HashSet<&String> = inicio.iter().filter(|x| x.repo.raiz == g.raiz).flat_map(|x| &x.repo.mudou).collect();
            let mudou: Vec<String> = g.mudou.iter().filter(|f| !ja.contains(f)).cloned().collect();
            if !mudou.is_empty() {
                inicio.push(Inicial { objetos: format!("{retrato}/{i}"), repo: Guardado { mudou, ..g.clone() } });
            }
        }
        armazem::gravar(&pasta(projeto, id)?.join(INICIO), &serde_json::to_string_pretty(&inicio)?)?;
        let _ = std::fs::remove_file(pasta(projeto, id)?.join(INICIO_DE_ANTES));
    }
    Ok(inicio.iter().filter_map(|x| x.objetos.split('/').next()).map(String::from).collect())
}

/// O que `voltar_ao_inicio` devolveria. `None`: não há início guardado.
pub fn inicio(projeto: &Path, id: &str) -> Option<Resumo> {
    let inicio = ler_inicio(projeto, id, INICIO);
    let (total, arquivos) = nomes(inicio.iter().map(|x| &x.repo));
    (total > 0).then(|| Resumo { acao: REINICIAR.into(), em: String::new(), desfeito: false, total, arquivos })
}

/// Todos os arquivos que o Desenvolvedor já mudou nesta task (caminhos inteiros).
pub fn mudados_pelo_agente(projeto: &Path, id: &str) -> Vec<PathBuf> {
    ler_inicio(projeto, id, INICIO).iter().flat_map(|x| x.repo.mudou.iter().map(|f| x.repo.raiz.join(f))).collect()
}

/// Devolve cada arquivo que o Desenvolvedor mudou ao que era antes de ele tocar nele, e
/// diz quantos eram diferentes. O que você tiver mudado nesses arquivos vai junto: por
/// isso fica um ponto, e "Desfazer" traz tudo de volta. Ou muda tudo, ou nada.
pub fn voltar_ao_inicio(projeto: &Path, id: &str, pastas: &[PathBuf], relato: Option<RelatoImplementacao>) -> Resultado<usize> {
    let inicio = ler_inicio(projeto, id, INICIO);
    if inicio.is_empty() {
        return Err(regra!("O app não tem o código de antes da implementação para devolver."));
    }
    for x in &inicio {
        conferir_lugar(&x.repo)?;
    }
    let retrato = retratar(projeto, id, pastas)?.ok_or_else(|| regra!("O app não tem o código de antes da implementação para devolver."))?;
    let voltar = pasta(projeto, id)?;
    // Da última para a primeira: uma pode ter criado um arquivo onde a outra tirou uma pasta.
    for x in inicio.iter().rev() {
        let feito = Repo::abrir(&x.repo.raiz, &x.repo.fora, voltar.join(&x.objetos)).and_then(|repo| repo.aplicar(&x.repo.antes, &x.repo.mudou));
        if let Err(e) = feito {
            retrato.devolver();
            return Err(nao_terminou(e));
        }
    }
    let nome = retrato.nome.clone();
    retrato.guardar(projeto, id, REINICIAR, relato, None, false)?;
    std::fs::rename(voltar.join(INICIO), voltar.join(INICIO_DE_ANTES))?;
    // Se nada era diferente, não ficou ponto deste reinício.
    Ok(ler(projeto, id).filter(|p| p.pasta == nome).map(|p| p.resumo().total).unwrap_or(0))
}

/// Você desfez o reinício: o código (se `com_codigo`) e o início de antes voltam.
pub fn desfazer_volta_ao_inicio(projeto: &Path, id: &str, com_codigo: bool) -> Resultado<()> {
    if com_codigo {
        trocar(projeto, id, false)?;
        // O ponto era do reinício, que não existe mais.
        let _ = std::fs::remove_file(arquivo(projeto, id)?);
    }
    let voltar = pasta(projeto, id)?;
    if voltar.join(INICIO_DE_ANTES).is_file() {
        std::fs::rename(voltar.join(INICIO_DE_ANTES), voltar.join(INICIO))?;
    }
    Ok(())
}
