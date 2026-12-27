//! O que o agente recebe por a task ter mais de um projeto: o bloco do prompt, as pastas a
//! mais e o que ele não pode tocar em cada uma.

use std::path::PathBuf;

use super::Membro;
use crate::constituicao::{self, Constituicao};
use crate::{armazem, git, workspace};

/// A Constituição que o CLI aplica na pasta em que o agente roda.
pub fn constituicao_do_principal(membros: &[Membro]) -> Constituicao {
    protegidos_em(&membros[0], &membros[0])
}

/// Os padrões protegidos em vigor num projeto da task: os dele, os dos
/// workspaces dele e, numa task de workspace, os do workspace da task.
pub(super) fn protegidos_em(m: &Membro, principal: &Membro) -> Constituicao {
    let mut c = constituicao::do_projeto(&m.casa);
    let mut herdados: Vec<String> = workspace::constituicoes_do_projeto(&m.casa).into_iter().flat_map(|(_, c)| c.protegidos).collect();
    if principal.so_memoria {
        herdados.extend(constituicao::do_projeto(&principal.casa).protegidos);
    }
    for p in herdados {
        if !c.protegidos.contains(&p) {
            c.protegidos.push(p);
        }
    }
    c
}

/// Os bloqueios do CLI fora da pasta em que o agente roda: nos outros projetos da
/// task, os protegidos, a `.memoria` e o ambiente de cada um; na pasta de um
/// workspace, tudo (ela só tem a memória, e quem grava é o app).
pub fn bloqueios_fora_do_principal(membros: &[Membro]) -> Vec<String> {
    let principal = &membros[0];
    let mut regras: Vec<String> = membros[1..].iter().flat_map(|m| constituicao::regras_de_bloqueio_em(&m.pasta, &protegidos_em(m, principal))).collect();
    let mut workspaces = workspace::do_projeto(&principal.casa);
    if principal.so_memoria {
        workspaces.push(principal.casa.clone());
    }
    // Com uma cópia, a pasta do projeto é a de outra task (ou a sua): só a memória, e só para ler.
    let nada_a_mais = Constituicao::default();
    regras.extend(membros.iter().filter(|m| m.casa != m.pasta).flat_map(|m| constituicao::regras_de_bloqueio_em(&m.casa, &nada_a_mais)));
    let tudo = Constituicao { artigos: Vec::new(), protegidos: vec!["/**".into()] };
    regras.extend(workspaces.iter().flat_map(|w| constituicao::regras_de_bloqueio_em(w, &tudo)));
    regras
}

/// As pastas dos outros projetos e, com uma cópia do código, a `.memoria` de verdade
/// do principal (para o `--add-dir`).
pub fn pastas_extras(membros: &[Membro]) -> Vec<PathBuf> {
    let memoria = membros.first().filter(|m| m.casa != m.pasta).map(|m| armazem::pasta_memoria(&m.casa));
    membros.iter().filter(|m| !m.principal).map(|m| m.pasta.clone()).chain(memoria).collect()
}

/// O bloco "Projetos desta task" do prompt. Vazio quando há um projeto só.
pub fn bloco_para_prompt(membros: &[Membro]) -> String {
    if membros.len() < 2 {
        return String::new();
    }
    let mut t = String::from("## Projetos desta task\n\n");
    if !membros[0].so_memoria {
        t.push_str("Esta task mexe em mais de um projeto. Todos estão acessíveis para você.\n\n");
    }
    for m in membros {
        let branch = git::branch_atual(&m.pasta).unwrap_or_else(|| "fora do Git".into());
        let teste = if m.config.comando_teste.is_empty() { "sem comando de teste".to_string() } else { format!("teste: `{}`", m.config.comando_teste) };
        if m.so_memoria {
            // O workspace não é um projeto: só diz de onde vêm a spec e as regras.
            t.push_str(&format!("Esta task é do workspace **{}** (`{}`), que só guarda a memória comum: não há código nele. O código está nos projetos abaixo, todos acessíveis para você. Mexa só nos que a task pede.\n\n", m.nome, m.pasta.display()));
            continue;
        }
        let papel = match (m.principal, m.papel.trim()) {
            (true, _) => "principal (onde a task mora) · ".to_string(),
            (false, "") => String::new(),
            (false, papel) => [papel, " · "].concat(),
        };
        t.push_str(&format!("- **{}** — {papel}`{}` · branch `{branch}` · {teste}\n", m.nome, m.pasta.display()));
        // As decisões de cada projeto (só os títulos): o contexto que não está no código.
        let decisoes = armazem::ler_ou_vazio(&armazem::arquivo_decisoes(&m.casa));
        let titulos: Vec<&str> = decisoes.lines().filter_map(|l| l.strip_prefix("## ")).take(8).collect();
        if !titulos.is_empty() {
            t.push_str(&format!("  Decisões de {}: {}\n", m.nome, titulos.join(" · ")));
        }
        // A Constituição do principal já está no prompt de sistema; a dos outros vem aqui.
        if !m.principal {
            let c = constituicao::do_projeto(&m.casa);
            if !c.artigos.is_empty() {
                t.push_str(&format!("  Regras de {} (cumpra ao mexer nele): {}\n", m.nome, c.artigos.join(" · ")));
            }
            if !c.protegidos.is_empty() {
                t.push_str(&format!("  Arquivos protegidos de {} (F4): {}\n", m.nome, c.protegidos.iter().map(|p| format!("`{p}`")).collect::<Vec<_>>().join(", ")));
            }
        }
    }
    t.push_str(
        "\nTrabalhe em cada projeto com os padrões dele (o CLAUDE.md de cada pasta). Mantenha coerentes os contratos entre eles (rotas, payloads, eventos, tipos compartilhados): o que um produz, o outro consome igual.\n\n",
    );
    t
}
