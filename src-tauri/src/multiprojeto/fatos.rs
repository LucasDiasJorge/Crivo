//! O diff e os fatos do gate, somados de todos os projetos da task.

use super::contexto::protegidos_em;
use super::{com_codigo, Membro};
use crate::ambiente::{self, Variavel};
use crate::erro::Resultado;
use crate::gates::Fatos;
use crate::git::{self, Diff};
use crate::{constituicao, contrato, migracoes, regra};

/// O diff de todos os projetos, um depois do outro, dividindo o limite entre eles.
/// Um projeto fora do Git é pulado; se nenhum está no Git, é erro (e não "nada mudou").
pub fn diff_combinado(membros: &[Membro], limite: usize) -> Resultado<Diff> {
    if membros.len() == 1 {
        let m = &membros[0];
        return git::diff_da_task(&m.pasta, &m.config.branch_base, limite);
    }
    let membros = com_codigo(membros);
    let parte = limite / membros.len().max(1);
    let mut total = Diff::default();
    if !membros.iter().any(|m| git::eh_repositorio(&m.pasta)) {
        return Err(regra!("Nenhum projeto da task é um repositório Git: não há diff para revisar."));
    }
    for m in membros {
        let Ok(d) = git::diff_da_task(&m.pasta, &m.config.branch_base, parte) else { continue };
        if d.texto.trim().is_empty() && d.novos.is_empty() {
            continue;
        }
        total.texto.push_str(&format!("# ===== projeto {} =====\n{}\n", m.nome, d.texto));
        total.estatistica.push_str(&format!("[{}]\n{}\n", m.nome, d.estatistica.trim_end()));
        total.novos.extend(d.novos.into_iter().map(|n| format!("{}/{n}", m.nome)));
        total.truncado |= d.truncado;
    }
    Ok(total)
}

/// Os fatos do gate em todos os projetos: protegidos (pela Constituição de cada
/// um) e segredos no código. Com mais de um projeto, o arquivo leva o nome dele.
pub fn fatos(membros: &[Membro], vars: &[Variavel]) -> Fatos {
    let varios = membros.len() > 1;
    let mut f = Fatos::default();
    let tem_segredo = vars.iter().any(|v| v.segredo);
    for m in com_codigo(membros) {
        let c = protegidos_em(m, &membros[0]);
        let alterados = git::arquivos_alterados(&m.pasta, &m.config.branch_base);
        let com_nome = |texto: String| if varios { format!("{}: {texto}", m.nome) } else { texto };
        f.protegidos_alterados.extend(constituicao::violacoes(&alterados, &c).into_iter().map(com_nome));
        f.migracoes_destrutivas.extend(migracoes_destrutivas(m, &alterados).into_iter().map(com_nome));
        match quebras_do_contrato(m, &alterados) {
            Ok(quebras) => f.quebras_do_contrato.extend(quebras.into_iter().map(com_nome)),
            Err(e) => f.contrato_ilegivel = Some(com_nome(e.to_string())),
        }
        if tem_segredo {
            for nome in segredos_no_codigo(m, vars) {
                if !f.segredos_no_codigo.contains(&nome) {
                    f.segredos_no_codigo.push(nome);
                }
            }
        }
    }
    f
}

fn segredos_no_codigo(m: &Membro, vars: &[Variavel]) -> Vec<String> {
    let Ok(diff) = git::diff_da_task(&m.pasta, &m.config.branch_base, usize::MAX) else { return Vec::new() };
    let mut texto = diff.texto;
    for novo in &diff.novos {
        // Arquivo novo não aparece no diff: lê (até 200 KB) para conferir.
        if let Ok(conteudo) = std::fs::read(m.pasta.join(novo)) {
            texto.push_str(&String::from_utf8_lossy(&conteudo[..conteudo.len().min(200_000)]));
        }
    }
    ambiente::segredos_no_texto(&texto, vars)
}

/// O que a task apaga nas migrações: num arquivo novo, vale ele todo; num que já
/// existia, só as linhas que entraram.
fn migracoes_destrutivas(m: &Membro, alterados: &[String]) -> Vec<String> {
    let delas: Vec<&String> = alterados.iter().filter(|a| migracoes::eh_migracao(a)).collect();
    if delas.is_empty() {
        return Vec::new();
    }
    let novos = git::arquivos_novos(&m.pasta).unwrap_or_default();
    let ponto = git::ponto_de_partida(&m.pasta, &m.config.branch_base);
    delas
        .into_iter()
        .flat_map(|arquivo| {
            let texto = if novos.contains(arquivo) {
                std::fs::read(m.pasta.join(arquivo)).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
            } else {
                let diff = git::git(&m.pasta, &["diff", "--no-color", "--no-ext-diff", "--unified=0", &ponto, "--", arquivo]).unwrap_or_default();
                diff.lines().filter(|l| l.starts_with('+') && !l.starts_with("+++")).map(|l| &l[1..]).collect::<Vec<_>>().join("\n")
            };
            migracoes::destrutivas(arquivo, &texto).into_iter().map(move |d| format!("{arquivo} ({d})"))
        })
        .collect()
}

/// O que a task quebrou no OpenAPI do projeto. Sem o arquivo entre os alterados, nada.
fn quebras_do_contrato(m: &Membro, alterados: &[String]) -> Resultado<Vec<String>> {
    let arquivo = m.config.contrato_api.trim().replace('\\', "/");
    let arquivo = arquivo.trim_start_matches("./");
    if arquivo.is_empty() || !alterados.iter().any(|a| a == arquivo) {
        return Ok(Vec::new());
    }
    let ponto = git::ponto_de_partida(&m.pasta, &m.config.branch_base);
    // Contrato novo: não havia o que quebrar.
    let Ok(antes) = git::git(&m.pasta, &["cat-file", "blob", &format!("{ponto}:./{arquivo}")]) else { return Ok(Vec::new()) };
    let depois = std::fs::read_to_string(m.pasta.join(arquivo)).map_err(|_| regra!("{arquivo} não está mais no projeto"))?;
    let ler = |texto: &str, qual: &str| contrato::ler(texto).map_err(|e| regra!("{arquivo}{qual}: {e}"));
    Ok(contrato::quebras(&ler(&antes, " (antes da task)")?, &ler(&depois, "")?))
}
