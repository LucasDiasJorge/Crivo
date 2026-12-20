//! Tasks com mais de um projeto (ex.: a API e o app web na mesma entrega).
//!
//! A task mora na `.memoria` do projeto **principal** (o que você abriu) e lista
//! os **outros projetos da task** (`Task::projetos`), cada um com o papel dele.
//! Para manter o contexto entre eles:
//!
//! - **prompt**: todo funcionário recebe o bloco "Projetos desta task" (pasta,
//!   branch, comando de teste e as decisões de cada um) e acesso às pastas
//!   (`--add-dir`; o Claude Code também lê o CLAUDE.md de cada uma);
//! - **contratos**: o Planejador escreve os contratos entre os projetos (quem
//!   produz, quem consome, como testar) e o Revisor confere os dois lados;
//! - **diff, verificação e gates** cobrem todos: o diff de cada um, o comando de
//!   teste de cada um e a Constituição (arquivos protegidos) de cada um;
//! - **do outro lado**: abrindo o projeto B, você vê as tasks de outros projetos
//!   que mexem nele (`tasks_relacionadas`).

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::ambiente::{self, Variavel};
use crate::armazem;
use crate::constituicao;
use crate::erro::Resultado;
use crate::gates::Fatos;
use crate::git::{self, Diff};
use crate::modelo::{agora, ConfigProjeto, Etapa, Task, Verificacao};
use crate::projeto;
use crate::verificacao;

/// Um projeto da task (o principal ou um dos outros), já com a configuração dele.
pub struct Membro {
    pub pasta: PathBuf,
    pub nome: String,
    /// O que ele é na task ("API do backend"). Vazio no principal.
    pub papel: String,
    pub principal: bool,
    pub config: ConfigProjeto,
}

fn nome_da_pasta(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string())
}

/// O principal e os outros projetos da task (os que ainda existem no disco).
pub fn membros(principal: &Path, task: &Task) -> Vec<Membro> {
    let mut lista = vec![Membro { pasta: principal.to_path_buf(), nome: nome_da_pasta(principal), papel: String::new(), principal: true, config: armazem::ler_config(principal) }];
    for p in &task.projetos {
        let pasta = PathBuf::from(&p.pasta);
        if !pasta.is_dir() {
            continue;
        }
        // Projeto não preparado: configuração padrão, com o comando de teste adivinhado.
        let mut config = armazem::ler_config(&pasta);
        if config.comando_teste.is_empty() {
            config.comando_teste = projeto::detectar_comando_teste(&pasta);
        }
        lista.push(Membro { nome: nome_da_pasta(&pasta), pasta, papel: p.papel.clone(), principal: false, config });
    }
    lista
}

/// Só as pastas dos outros projetos (para o `--add-dir`).
pub fn pastas_extras(membros: &[Membro]) -> Vec<PathBuf> {
    membros.iter().filter(|m| !m.principal).map(|m| m.pasta.clone()).collect()
}

/// O bloco "Projetos desta task" do prompt. Vazio quando há um projeto só.
pub fn bloco_para_prompt(membros: &[Membro]) -> String {
    if membros.len() < 2 {
        return String::new();
    }
    let mut t = String::from("## Projetos desta task\n\nEsta task mexe em mais de um projeto. Todos estão acessíveis para você.\n\n");
    for m in membros {
        let branch = git::branch_atual(&m.pasta).unwrap_or_else(|| "fora do Git".into());
        let teste = if m.config.comando_teste.is_empty() { "sem comando de teste".to_string() } else { format!("teste: `{}`", m.config.comando_teste) };
        let papel = if m.principal { "principal (onde a task mora)".to_string() } else { m.papel.clone() };
        t.push_str(&format!("- **{}** — {papel} · `{}` · branch `{branch}` · {teste}\n", m.nome, m.pasta.display()));
        // As decisões de cada projeto (só os títulos): o contexto que não está no código.
        let decisoes = armazem::ler_ou_vazio(&armazem::arquivo_decisoes(&m.pasta));
        let titulos: Vec<&str> = decisoes.lines().filter_map(|l| l.strip_prefix("## ")).take(8).collect();
        if !titulos.is_empty() {
            t.push_str(&format!("  Decisões de {}: {}\n", m.nome, titulos.join(" · ")));
        }
    }
    t.push_str(
        "\nTrabalhe em cada projeto com os padrões dele (o CLAUDE.md de cada pasta). Mantenha coerentes os contratos entre eles (rotas, payloads, eventos, tipos compartilhados): o que um produz, o outro consome igual.\n\n",
    );
    t
}

/// O diff de todos os projetos, um depois do outro, dividindo o limite entre eles.
pub fn diff_combinado(membros: &[Membro], limite: usize) -> Resultado<Diff> {
    if membros.len() == 1 {
        let m = &membros[0];
        return git::diff_da_task(&m.pasta, &m.config.branch_base, limite);
    }
    let parte = limite / membros.len();
    let mut total = Diff::default();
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

/// O `--stat` de cada projeto, para a tela.
pub fn estatistica(membro: &Membro) -> String {
    git::estatistica(&membro.pasta, &membro.config.branch_base)
}

/// Os fatos do gate em todos os projetos: protegidos (pela Constituição de cada
/// um) e segredos no código. Com mais de um projeto, o arquivo leva o nome dele.
pub fn fatos(membros: &[Membro], vars: &[Variavel]) -> Fatos {
    let varios = membros.len() > 1;
    let mut f = Fatos::default();
    let tem_segredo = vars.iter().any(|v| v.segredo);
    for m in membros {
        let c = constituicao::analisar(&armazem::ler_ou_vazio(&armazem::arquivo_constituicao(&m.pasta)));
        let alterados = git::arquivos_alterados(&m.pasta, &m.config.branch_base);
        for v in constituicao::violacoes(&alterados, &c) {
            f.protegidos_alterados.push(if varios { format!("{}: {v}", m.nome) } else { v });
        }
        if tem_segredo {
            if let Ok(diff) = git::diff_da_task(&m.pasta, &m.config.branch_base, usize::MAX) {
                let mut texto = diff.texto;
                for novo in &diff.novos {
                    // Arquivo novo não aparece no diff: lê (até 200 KB) para conferir.
                    if let Ok(conteudo) = std::fs::read(m.pasta.join(novo)) {
                        texto.push_str(&String::from_utf8_lossy(&conteudo[..conteudo.len().min(200_000)]));
                    }
                }
                for nome in ambiente::segredos_no_texto(&texto, vars) {
                    if !f.segredos_no_codigo.contains(&nome) {
                        f.segredos_no_codigo.push(nome);
                    }
                }
            }
        }
    }
    f
}

/// Roda o comando de teste de cada projeto (um depois do outro) e junta numa
/// verificação só: passa se todos passarem.
pub fn verificar_todos(membros: &[Membro], ambiente: &[(String, String)], ao_iniciar: impl Fn(u32)) -> Resultado<Verificacao> {
    let com_teste: Vec<&Membro> = membros.iter().filter(|m| !m.config.comando_teste.trim().is_empty()).collect();
    if com_teste.len() <= 1 {
        let m = com_teste.first().copied().unwrap_or(&membros[0]);
        return verificacao::rodar(&m.pasta, &m.config.comando_teste, ambiente, &ao_iniciar);
    }
    let mut juntos = Verificacao { ok: true, em: agora(), ..Default::default() };
    let mut comandos = Vec::new();
    for m in com_teste {
        let v = verificacao::rodar(&m.pasta, &m.config.comando_teste, ambiente, &ao_iniciar)?;
        comandos.push(format!("{}: {}", m.nome, v.comando));
        juntos.ok &= v.ok;
        if !v.ok && juntos.codigo_saida.is_none() {
            juntos.codigo_saida = v.codigo_saida;
        }
        juntos.duracao_ms += v.duracao_ms;
        juntos.saida.push_str(&format!("===== {} ({}): {} =====\n{}\n\n", m.nome, v.comando, if v.ok { "passou" } else { "falhou" }, v.saida));
    }
    juntos.comando = comandos.join(" · ");
    juntos.em = agora();
    Ok(juntos)
}

// ---------------------------------------------------------------------------
// Do outro lado: tasks de outros projetos que mexem neste
// ---------------------------------------------------------------------------

/// Uma task de outro projeto que inclui o projeto aberto.
#[derive(Serialize, Clone, Debug)]
pub struct TaskDeOutroProjeto {
    pub projeto_pasta: String,
    pub projeto_nome: String,
    pub id: String,
    pub titulo: String,
    pub etapa: Etapa,
    /// O papel deste projeto naquela task.
    pub papel: String,
}

/// Procura nos projetos recentes as tasks que listam `pasta` entre os projetos delas.
pub fn tasks_relacionadas(dir_app: &Path, pasta: &Path) -> Vec<TaskDeOutroProjeto> {
    let alvo = normalizar(pasta);
    armazem::ler_recentes(dir_app)
        .into_iter()
        .filter(|r| normalizar(Path::new(r)) != alvo)
        .flat_map(|r| {
            let outro = PathBuf::from(&r);
            // Cada closure interna leva a sua cópia do alvo (a de fora segue em uso).
            let alvo = alvo.clone();
            armazem::listar_tasks(&outro).into_iter().filter_map(move |t| {
                let ligacao = t.projetos.iter().find(|p| normalizar(Path::new(&p.pasta)) == alvo)?;
                Some(TaskDeOutroProjeto {
                    projeto_pasta: r.clone(),
                    projeto_nome: nome_da_pasta(&outro),
                    papel: ligacao.papel.clone(),
                    id: t.id,
                    titulo: t.titulo,
                    etapa: t.etapa,
                })
            })
        })
        .collect()
}

/// Caminho comparável: barras iguais, sem barra no fim, minúsculo (Windows).
fn normalizar(p: &Path) -> String {
    p.display().to_string().replace('\\', "/").trim_end_matches('/').to_lowercase()
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::modelo::ProjetoDaTask;

    fn pasta_temp(nome: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tfl-multi-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn um_projeto_so_nao_muda_o_prompt() {
        let a = pasta_temp("um");
        let m = membros(&a, &Task::default());
        assert_eq!(m.len(), 1);
        assert!(bloco_para_prompt(&m).is_empty());
        std::fs::remove_dir_all(&a).unwrap();
    }

    #[test]
    fn bloco_lista_projetos_papeis_e_decisoes() {
        let (a, b) = (pasta_temp("principal"), pasta_temp("api"));
        std::fs::write(b.join("Cargo.toml"), "[package]").unwrap();
        crate::projeto::preparar(&b, false).unwrap();
        crate::memoria::gravar(
            &b,
            "001-x",
            "2026-12-20",
            &[crate::modelo::ItemMemoria { tipo: crate::modelo::TipoMemoria::Decisao, titulo: "Erros em RFC 7807".into(), texto: "x".into(), motivo: String::new() }],
        )
        .unwrap();
        let task = Task { projetos: vec![ProjetoDaTask { pasta: b.display().to_string(), papel: "API do backend".into() }], ..Default::default() };
        let m = membros(&a, &task);
        assert_eq!(m.len(), 2);
        let t = bloco_para_prompt(&m);
        assert!(t.contains("API do backend"));
        assert!(t.contains("teste: `cargo test`"), "comando de teste do outro projeto");
        assert!(t.contains("Erros em RFC 7807"), "decisões do outro projeto entram");
        assert_eq!(pastas_extras(&m), vec![b.clone()]);
        std::fs::remove_dir_all(&a).unwrap();
        std::fs::remove_dir_all(&b).unwrap();
    }

    #[test]
    fn projeto_que_sumiu_do_disco_fica_de_fora() {
        let a = pasta_temp("sumiu");
        let task = Task { projetos: vec![ProjetoDaTask { pasta: "Z:/nao/existe".into(), papel: String::new() }], ..Default::default() };
        assert_eq!(membros(&a, &task).len(), 1);
        std::fs::remove_dir_all(&a).unwrap();
    }
}
