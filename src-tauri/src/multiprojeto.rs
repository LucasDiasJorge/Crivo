//! Tasks com mais de um projeto (ex.: a API e o app web na mesma entrega).
//!
//! A task mora na `.memoria` do projeto **principal** (o que você abriu) e lista
//! os **outros projetos da task** (`Task::projetos`), cada um com o papel dele.
//! Para manter o contexto entre eles:
//!
//! - **prompt**: todo agente recebe o bloco "Projetos desta task" (pasta,
//!   branch, comando de teste e as decisões de cada um) e acesso às pastas
//!   (`--add-dir`; o Claude Code também lê o CLAUDE.md de cada uma);
//! - **contratos**: o Planejador escreve os contratos entre os projetos (quem
//!   produz, quem consome, como testar) e o Revisor confere os dois lados;
//! - **diff, verificação e gates** cobrem todos: o diff de cada um, o comando de
//!   teste de cada um e a Constituição (arquivos protegidos) de cada um;
//! - **do outro lado**: abrindo o projeto B, você vê as tasks de outros projetos
//!   que mexem nele (`tasks_relacionadas`).
//!
//! Numa task de **workspace** (workspace.rs) é igual, com uma diferença: o
//! principal é a pasta do workspace, que só tem a memória (`Membro::so_memoria`).
//! O diff, os testes e os fatos do gate vêm só dos projetos.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::ambiente::{self, Variavel};
use crate::armazem;
use crate::constituicao::{self, Constituicao};
use crate::erro::Resultado;
use crate::gates::Fatos;
use crate::git::{self, Diff};
use crate::contrato;
use crate::copia;
use crate::migracoes;
use crate::modelo::{agora, ChecagemDoProjeto, ConfigProjeto, Etapa, ParteDaVerificacao, Task, Verificacao};
use crate::projeto;
use crate::regra;
use crate::verificacao;
use crate::workspace;

/// Um projeto da task (o principal ou um dos outros), já com a configuração dele.
pub struct Membro {
    /// Onde está o código: a pasta do projeto ou, se a task tem uma cópia só dela
    /// (copia.rs), a da cópia.
    pub pasta: PathBuf,
    /// A pasta do projeto, onde fica a `.memoria` dele. Igual a `pasta` sem cópia.
    pub casa: PathBuf,
    pub nome: String,
    /// O que ele é na task ("API do backend"). Vazio no principal.
    pub papel: String,
    pub principal: bool,
    /// O principal é um workspace: tem a memória da task, mas não tem código.
    pub so_memoria: bool,
    pub config: ConfigProjeto,
}

fn nome_da_pasta(p: &Path) -> String {
    workspace::nome(p)
}

/// O principal e os outros projetos da task (os que ainda existem no disco).
pub fn membros(principal: &Path, task: &Task) -> Vec<Membro> {
    let mut lista = vec![Membro {
        pasta: copia::pasta_do_codigo(principal, task),
        casa: principal.to_path_buf(),
        nome: nome_da_pasta(principal),
        papel: String::new(),
        principal: true,
        so_memoria: workspace::eh_workspace(principal),
        config: armazem::ler_config(principal),
    }];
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
        lista.push(Membro { nome: nome_da_pasta(&pasta), pasta: copia::pasta_do_codigo(&pasta, task), casa: pasta, papel: p.papel.clone(), principal: false, so_memoria: false, config });
    }
    if lista[0].so_memoria {
        lista[0].config = workspace::com_a_dos_projetos(lista[0].config.clone(), lista[1..].iter().map(|m| m.casa.as_path()));
    }
    lista
}

/// Os que têm código (todos, menos a pasta de um workspace).
fn com_codigo(membros: &[Membro]) -> Vec<&Membro> {
    membros.iter().filter(|m| !m.so_memoria).collect()
}

/// A configuração que vale para a task. Num workspace, o comando de teste é a
/// soma dos comandos dos projetos (é o que o gate e o prompt precisam saber).
pub fn config_da_task(membros: &[Membro]) -> ConfigProjeto {
    let mut config = membros[0].config.clone();
    if membros[0].so_memoria {
        let com_teste: Vec<&Membro> = membros.iter().filter(|m| !m.config.comando_teste.trim().is_empty()).collect();
        config.comando_teste = match com_teste.as_slice() {
            [um] => um.config.comando_teste.clone(),
            varios => varios.iter().map(|m| format!("{}: {}", m.nome, m.config.comando_teste)).collect::<Vec<_>>().join(" · "),
        };
        config.checagens = membros[1..]
            .iter()
            .flat_map(|m| m.config.checagens.iter().map(|c| ChecagemDoProjeto { nome: format!("{} · {}", m.nome, c.nome), comando: c.comando.clone() }))
            .collect();
    }
    config
}

/// A Constituição que o CLI aplica na pasta em que o agente roda.
pub fn constituicao_do_principal(membros: &[Membro]) -> Constituicao {
    protegidos_em(&membros[0], &membros[0])
}

/// Os padrões protegidos em vigor num projeto da task: os dele, os dos
/// workspaces dele e, numa task de workspace, os do workspace da task.
fn protegidos_em(m: &Membro, principal: &Membro) -> Constituicao {
    let mut c = constituicao::analisar(&armazem::ler_ou_vazio(&armazem::arquivo_constituicao(&m.casa)));
    let mut herdados: Vec<String> = workspace::constituicoes_do_projeto(&m.casa).into_iter().flat_map(|(_, c)| c.protegidos).collect();
    if principal.so_memoria {
        herdados.extend(constituicao::analisar(&armazem::ler_ou_vazio(&armazem::arquivo_constituicao(&principal.casa))).protegidos);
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
            let c = constituicao::analisar(&armazem::ler_ou_vazio(&armazem::arquivo_constituicao(&m.casa)));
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

/// Do que passou, só o fim interessa: o resto só encheria o prompt da correção.
const SAIDA_DO_QUE_PASSOU: usize = 500;

/// Roda as checagens e o comando de teste de cada projeto (um depois do outro) e junta
/// numa verificação só: passa se todos passarem. Um que falha não segura os outros: a
/// correção vê tudo de uma vez. Se `deve_parar`, os que faltam não rodam, e o resultado
/// não vale.
pub fn verificar_todos(membros: &[Membro], ambiente: &[(String, String)], ao_iniciar: impl Fn(u32), deve_parar: impl Fn() -> bool) -> Resultado<Verificacao> {
    // Num workspace, a config do principal é a soma das dos projetos: rodar é com eles.
    let provas: Vec<(&Membro, ChecagemDoProjeto)> = com_codigo(membros).into_iter().flat_map(|m| m.config.provas().into_iter().map(move |p| (m, p))).collect();
    if provas.len() <= 1 {
        let (pasta, comando) = provas.first().map(|(m, p)| (&m.pasta, p.comando.as_str())).unwrap_or((&membros[0].pasta, ""));
        return verificacao::rodar(pasta, comando, ambiente, &ao_iniciar);
    }
    let varios_projetos = provas.iter().any(|(m, _)| m.casa != provas[0].0.casa);
    let mut juntos = Verificacao { ok: true, em: agora(), ..Default::default() };
    let mut comandos = Vec::new();
    for (m, prova) in &provas {
        if deve_parar() {
            break;
        }
        // O nome dos testes já é o do projeto, quando cada um só tem isso.
        let nome = match (varios_projetos, m.config.checagens.is_empty()) {
            (true, true) => m.nome.clone(),
            (true, false) => format!("{} · {}", m.nome, prova.nome),
            (false, _) => prova.nome.clone(),
        };
        let v = verificacao::rodar(&m.pasta, &prova.comando, ambiente, &ao_iniciar)?;
        comandos.push(format!("{nome}: {}", v.comando));
        juntos.ok &= v.ok;
        if !v.ok && juntos.codigo_saida.is_none() {
            juntos.codigo_saida = v.codigo_saida;
        }
        juntos.duracao_ms += v.duracao_ms;
        let saida = if v.ok { verificacao::final_do_texto(&v.saida, SAIDA_DO_QUE_PASSOU) } else { v.saida };
        juntos.saida.push_str(&format!("===== {nome} ({}): {} =====\n{saida}\n\n", v.comando, if v.ok { "passou" } else { "falhou" }));
        juntos.partes.push(ParteDaVerificacao { nome, comando: v.comando, ok: v.ok, codigo_saida: v.codigo_saida, duracao_ms: v.duracao_ms });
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
    pub pequena: bool,
    /// O papel deste projeto naquela task.
    pub papel: String,
    pub tags: Vec<String>,
    // O mesmo que a lista mostra das tasks daqui (veja `projeto::ItemTask`).
    pub criada_em: String,
    pub custo_usd: f64,
    pub custo_incompleto: bool,
    pub perguntas: usize,
}

/// Procura nos projetos recentes e nos workspaces de `pasta` as tasks que a
/// listam entre os projetos delas.
pub fn tasks_relacionadas(dir_app: &Path, pasta: &Path) -> Vec<TaskDeOutroProjeto> {
    let alvo = normalizar(pasta);
    let dos_workspaces = workspace::do_projeto(pasta).into_iter().map(|w| w.display().to_string());
    dos_workspaces
        .chain(armazem::ler_recentes(dir_app))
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
                    custo_usd: t.custo_total(),
                    custo_incompleto: t.custo_incompleto(),
                    perguntas: t.perguntas_abertas(),
                    criada_em: t.criada_em,
                    id: t.id,
                    titulo: t.titulo,
                    etapa: t.etapa,
                    pequena: t.pequena,
                    tags: t.tags,
                })
            })
        })
        .collect()
}

/// Caminho comparável: barras iguais, sem barra no fim, minúsculo (Windows).
pub(crate) fn normalizar(p: &Path) -> String {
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
            &[crate::modelo::ItemMemoria { tipo: crate::modelo::TipoMemoria::Decisao, titulo: "Erros em RFC 7807".into(), texto: "x".into(), motivo: String::new(), destino: String::new() }],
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
