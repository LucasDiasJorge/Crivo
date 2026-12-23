//! Gravar na memória do projeto. Só acontece no fim de uma task, a pedido do dev
//! (a trava está em `fluxo::gravar_memoria`).
//!
//! - **Decisão** → acrescentada ao fim de `.memoria/decisoes.md`.
//! - **Aprendizado** → acrescentado na seção `## Aprendizados` do `CLAUDE.md`
//!   (que o Claude Code lê sozinho em toda execução: o próximo agente já
//!   sabe, sem gastar tokens redescobrindo).

use std::path::Path;

use crate::armazem;
use crate::erro::Resultado;
use crate::modelo::{ItemMemoria, TipoMemoria};
use crate::regra;
use crate::spec;

/// Grava os itens. Devolve os arquivos alterados.
pub fn gravar(projeto: &Path, task_id: &str, data: &str, itens: &[ItemMemoria]) -> Resultado<Vec<String>> {
    let itens: Vec<&ItemMemoria> = itens.iter().filter(|i| !i.titulo.trim().is_empty() && !i.texto.trim().is_empty()).collect();
    if itens.is_empty() {
        return Err(regra!("Nada para gravar: preencha título e texto de ao menos um item."));
    }
    let mut alterados = Vec::new();

    let decisoes: Vec<&&ItemMemoria> = itens.iter().filter(|i| i.tipo == TipoMemoria::Decisao).collect();
    if !decisoes.is_empty() {
        let caminho = armazem::arquivo_decisoes(projeto);
        let mut texto = armazem::ler_ou_vazio(&caminho);
        for d in decisoes {
            texto.push_str(&formatar_decisao(d, task_id, data));
        }
        armazem::gravar(&caminho, &texto)?;
        alterados.push(".memoria/decisoes.md".to_string());
    }

    let aprendizados: Vec<String> = itens
        .iter()
        .filter(|i| i.tipo == TipoMemoria::Aprendizado)
        .map(|i| format!("- **{}**: {}", i.titulo.trim(), i.texto.trim()))
        .collect();
    if !aprendizados.is_empty() {
        let caminho = projeto.join("CLAUDE.md");
        let atual = armazem::ler_ou_vazio(&caminho);
        armazem::gravar(&caminho, &acrescentar_aprendizados(&atual, &aprendizados))?;
        alterados.push("CLAUDE.md".to_string());
    }
    Ok(alterados)
}

/// Uma entrada de `decisoes.md`.
pub fn formatar_decisao(item: &ItemMemoria, task_id: &str, data: &str) -> String {
    let dia = data.get(..10).unwrap_or(data);
    let mut s = format!("\n## {dia} · {}\n\n{}\n", item.titulo.trim(), item.texto.trim());
    if !item.motivo.trim().is_empty() {
        s.push_str(&format!("\n- **Por quê:** {}\n", item.motivo.trim()));
    }
    s.push_str(&format!("- **Task:** {task_id}\n"));
    s
}

/// Põe as linhas no fim da seção `## Aprendizados` (criando a seção se faltar).
pub fn acrescentar_aprendizados(claude_md: &str, linhas: &[String]) -> String {
    let novas = linhas.join("\n");
    let alvo = "aprendizados";
    let todas: Vec<&str> = claude_md.lines().collect();
    let inicio = todas.iter().position(|l| l.strip_prefix("## ").map(|n| spec::normalizar(n) == alvo).unwrap_or(false));

    match inicio {
        None => {
            let base = if claude_md.trim().is_empty() { "# CLAUDE.md\n".to_string() } else { claude_md.trim_end().to_string() };
            format!("{base}\n\n## Aprendizados\n\n{novas}\n")
        }
        Some(i) => {
            let fim = todas[i + 1..].iter().position(|l| l.starts_with("## ")).map(|p| i + 1 + p).unwrap_or(todas.len());
            let secao = todas[i..fim].join("\n");
            let secao = format!("{}\n{novas}", secao.trim_end());
            let mut partes = vec![todas[..i].join("\n"), secao];
            if fim < todas.len() {
                partes.push(String::new());
                partes.push(todas[fim..].join("\n"));
            }
            format!("{}\n", partes.join("\n").trim_end())
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn item(tipo: TipoMemoria) -> ItemMemoria {
        ItemMemoria { tipo, titulo: "Usar SQLite".into(), texto: "Banco local.".into(), motivo: "Sem servidor.".into(), destino: String::new() }
    }

    #[test]
    fn decisao_tem_data_titulo_motivo_e_task() {
        let s = formatar_decisao(&item(TipoMemoria::Decisao), "003-db", "2026-12-20T10:00:00-03:00");
        assert!(s.contains("## 2026-12-20 · Usar SQLite"));
        assert!(s.contains("**Por quê:** Sem servidor."));
        assert!(s.contains("**Task:** 003-db"));
    }

    #[test]
    fn aprendizado_entra_no_fim_da_secao_certa() {
        let md = "# C\n\n## Aprendizados\n- velho\n\n## Outra\nx\n";
        let novo = acrescentar_aprendizados(md, &["- novo".into()]);
        let pos_velho = novo.find("- velho").unwrap();
        let pos_novo = novo.find("- novo").unwrap();
        let pos_outra = novo.find("## Outra").unwrap();
        assert!(pos_velho < pos_novo && pos_novo < pos_outra, "{novo}");
    }

    #[test]
    fn cria_a_secao_se_faltar() {
        let novo = acrescentar_aprendizados("# C\n", &["- a".into()]);
        assert!(novo.ends_with("## Aprendizados\n\n- a\n"));
    }
}
