//! O que a tela de uma task mostra, com o gate avaliado.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;

use super::{destinos_da_memoria, teto_da_task, DestinoMemoria};
use crate::ambiente::{self, ArquivoDado};
use crate::anexos_da_task::{self, AnexosDaTask};
use crate::diff::{self, ListaDiff};
use crate::erro::Resultado;
use crate::erros_repetidos::{self, ErroRepetido};
use crate::gates::{self, Fatos, Gate};
use crate::modelo::{ConfigProjeto, Etapa, ProjetoDaTask, Task};
use crate::multiprojeto::{self, Membro};
use crate::reinicio::{self, Reinicio};
use crate::spec::{self, Criterio, Spec};
use crate::{armazem, conferido, copia, git, regra, scripts, scripts_qa, voltar_atras, workspace};

/// Tudo o que a tela de uma task precisa, de uma vez.
#[derive(Serialize, Clone, Debug)]
pub struct VisaoTask {
    pub task: Task,
    pub spec_md: String,
    pub criterios: Vec<Criterio>,
    pub gate: Gate,
    pub custo_usd: f64,
    pub tokens: u64,
    pub branch: Option<String>,
    pub comando_teste: String,
    /// Variáveis de ambiente da task: só nome, se é segredo e de onde vem (sem valor).
    pub ambiente: Vec<NomeVariavel>,
    /// O que mudou no código, em todos os projetos (vazio antes de Implementar).
    pub mudancas: ListaDiff,
    /// Enquanto ninguém implementou pelo app: quantos arquivos a branch já mudou. Com algum,
    /// dá para pôr a task em dia pelo código (progresso.rs).
    pub arquivos_na_branch: usize,
    /// Como rodar à mão o script de cada critério do último QA (`CA-01` → comando)…
    pub comandos_qa: BTreeMap<String, String>,
    /// …e em que pasta.
    pub pasta_dos_testes: String,
    /// O reinício que ainda dá para desfazer.
    pub reinicio: Option<Reinicio>,
    /// O que "Reiniciar" pode devolver do código: antes de o Desenvolvedor começar.
    pub codigo_inicial: Option<voltar_atras::Resumo>,
    /// Dados de teste da task e do projeto.
    pub dados: Vec<ArquivoDado>,
    /// Os que vieram da task do Jira ou da issue.
    pub anexos: AnexosDaTask,
    /// Os outros projetos da task, com a branch de cada um.
    pub projetos: Vec<VisaoProjetoDaTask>,
    /// Onde mais a memória desta task pode ser gravada, no fim.
    pub destinos_da_memoria: Vec<DestinoMemoria>,
    /// Em Revisar: os erros desta task que já se repetiram em outras.
    pub erros_repetidos: Vec<ErroRepetido>,
    /// Do Implementar ao QA: a última execução que mudou o código, para desfazer.
    pub voltar_atras: Option<voltar_atras::Resumo>,
    /// Quanto a task pode gastar (0 = sem teto).
    pub teto_usd: f64,
    /// Os nomes das checagens que rodam junto dos testes.
    pub checagens: Vec<String>,
    /// As tasks que esperam esta terminar.
    pub partes_seguintes: Vec<TaskLigada>,
    /// O nome proposto para a branch da task.
    pub branch_sugerida: String,
    pub branch_base: String,
}

/// Outra task ligada a esta pela ordem (esta depende dela, ou ela desta).
#[derive(Serialize, Clone, Debug)]
pub struct TaskLigada {
    pub id: String,
    pub titulo: String,
    pub etapa: Etapa,
}

/// As tasks que dependem desta. Só numa task dividida: listar as outras tem um custo.
fn partes_seguintes(projeto: &Path, task: &Task) -> Vec<TaskLigada> {
    if !task.dividida {
        return Vec::new();
    }
    let depende = |t: &Task| t.depende_de.as_deref() == Some(task.id.as_str());
    armazem::listar_tasks(projeto).into_iter().filter(depende).map(|t| TaskLigada { id: t.id, titulo: t.titulo, etapa: t.etapa }).collect()
}

/// Um outro projeto da task, para a tela.
#[derive(Serialize, Clone, Debug)]
pub struct VisaoProjetoDaTask {
    pub pasta: String,
    pub nome: String,
    pub papel: String,
    pub existe: bool,
    pub branch: Option<String>,
    pub comando_teste: String,
}

/// Uma variável de ambiente sem o valor (para a tela da task).
#[derive(Serialize, Clone, Debug)]
pub struct NomeVariavel {
    pub nome: String,
    pub segredo: bool,
    /// `true` se vem do arquivo da task; `false` se vem do comum.
    pub da_task: bool,
}

pub fn abrir_task(projeto: &Path, id: &str) -> Resultado<VisaoTask> {
    visao(projeto, armazem::ler_task(projeto, id)?)
}

/// Como a task fica numa etapa que já passou: a mesma visão, com a etapa trocada
/// só em memória (nada é gravado) e o gate daquela etapa avaliado agora.
/// A tela mostra isso só para ler; a task continua onde está.
pub fn ver_etapa(projeto: &Path, id: &str, etapa: Etapa) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    if etapa > task.etapa {
        return Err(regra!("{} ainda não foi feita: avance etapa por etapa.", etapa.nome()));
    }
    task.etapa = etapa;
    visao(projeto, task)
}

/// Monta a visão a partir da task (lê a spec e avalia o gate).
pub(super) fn visao(projeto: &Path, task: Task) -> Resultado<VisaoTask> {
    git::sem_repetir(|| montar(projeto, task))
}

fn montar(projeto: &Path, task: Task) -> Resultado<VisaoTask> {
    let membros = multiprojeto::membros(projeto, &task);
    let principal = &membros[0];
    let config = multiprojeto::config_da_task(&membros);
    let spec_md = armazem::ler_spec(projeto, &task.id)?;
    let spec = spec::analisar(&spec_md);
    let reinicio = reinicio::ultimo(projeto, &task, &spec_md);
    let mexe_no_codigo = (Etapa::Implementar..=Etapa::Qa).contains(&task.etapa);
    // O diff só interessa depois que há código.
    let mudancas = if task.etapa >= Etapa::Implementar { diff::da_task(&membros, &voltar_atras::mudados_pelo_agente(projeto, &task.id)) } else { ListaDiff::default() };
    Ok(VisaoTask {
        gate: avaliar(projeto, &task, &spec, &membros, &config)?,
        arquivos_na_branch: match task.etapa {
            Etapa::Especificar | Etapa::Planejar => diff::quantos(&membros),
            Etapa::Implementar if task.implementacao.is_none() => mudancas.arquivos.len() + mudancas.omitidos,
            _ => 0,
        },
        mudancas,
        // O ponto de um reinício se desfaz junto dele, enquanto ele ainda puder.
        voltar_atras: if mexe_no_codigo && reinicio.is_none() { voltar_atras::ler(projeto, &task.id).map(|p| p.resumo()) } else { None },
        reinicio,
        codigo_inicial: voltar_atras::inicio(projeto, &task.id),
        comandos_qa: comandos_do_qa(projeto, principal, &task),
        pasta_dos_testes: principal.pasta.display().to_string(),
        erros_repetidos: if task.etapa == Etapa::Revisar { erros_repetidos::da_task(projeto, &task.id) } else { Vec::new() },
        destinos_da_memoria: destinos_da_memoria(projeto, &task),
        custo_usd: task.custo_total(),
        tokens: task.tokens_total(),
        branch: if principal.so_memoria { None } else { git::branch_atual(&principal.pasta) },
        teto_usd: teto_da_task(&task, &config),
        // Os testes, quando há, também são uma prova, mas a tela os mostra à parte.
        checagens: config.checagens_com_comando().into_iter().map(|c| c.nome).collect(),
        partes_seguintes: partes_seguintes(projeto, &task),
        branch_sugerida: copia::branch_sugerida(&task),
        branch_base: config.branch_base,
        comando_teste: config.comando_teste,
        ambiente: nomes_do_ambiente(projeto, &task.id)?,
        dados: ambiente::listar_dados(projeto, Some(&task.id))?,
        anexos: anexos_da_task::ler(projeto, &task.id)?,
        projetos: task.projetos.iter().map(|p| projeto_da_task(p, &membros)).collect(),
        criterios: spec.criterios,
        spec_md,
        task,
    })
}

fn comandos_do_qa(projeto: &Path, principal: &Membro, task: &Task) -> BTreeMap<String, String> {
    let ultimos = task.qa.last().into_iter().flat_map(|q| &q.resultados);
    ultimos.filter(|r| !r.script.is_empty()).map(|r| (r.id.clone(), scripts::comando_em(projeto, &principal.pasta, &task.id, scripts_qa::PASTA, &r.script))).collect()
}

fn nomes_do_ambiente(projeto: &Path, id: &str) -> Resultado<Vec<NomeVariavel>> {
    let (da_task, _) = ambiente::analisar(&ambiente::ler_texto(projeto, Some(id))?);
    let todas = ambiente::carregar(projeto, id)?.into_iter();
    Ok(todas.map(|v| NomeVariavel { da_task: da_task.iter().any(|t| t.nome == v.nome), nome: v.nome, segredo: v.segredo }).collect())
}

fn projeto_da_task(p: &ProjetoDaTask, membros: &[Membro]) -> VisaoProjetoDaTask {
    let m = membros.iter().find(|m| !m.principal && m.casa == Path::new(&p.pasta));
    VisaoProjetoDaTask {
        pasta: p.pasta.clone(),
        nome: workspace::nome(Path::new(&p.pasta)),
        papel: p.papel.clone(),
        existe: m.is_some(),
        branch: m.and_then(|m| git::branch_atual(&m.pasta)),
        comando_teste: m.map(|m| m.config.comando_teste.clone()).unwrap_or_default(),
    }
}

/// Avalia o gate da etapa atual da task.
pub(crate) fn avaliar_gate(projeto: &Path, task: &Task, spec: &Spec) -> Resultado<Gate> {
    let membros = multiprojeto::membros(projeto, task);
    avaliar(projeto, task, spec, &membros, &multiprojeto::config_da_task(&membros))
}

/// O gate com os fatos que só o disco sabe: arquivos protegidos alterados, segredos no
/// código e o que mudou desde cada conferência (em todos os projetos da task, do
/// Implementar ao QA), e os projetos que o plano não cita (no Planejar).
fn avaliar(projeto: &Path, task: &Task, spec: &Spec, membros: &[Membro], config: &ConfigProjeto) -> Resultado<Gate> {
    let mut fatos = if (Etapa::Implementar..=Etapa::Qa).contains(&task.etapa) {
        Fatos { mudancas: conferido::mudancas(membros, task), ..multiprojeto::fatos(membros, &ambiente::carregar(projeto, &task.id)?) }
    } else {
        Fatos::default()
    };
    fatos.dependencia = dependencia_aberta(projeto, task);
    // Numa task de workspace todos os projetos entram: não citar um é normal.
    if task.etapa == Etapa::Planejar && !membros[0].so_memoria {
        let plano = spec::normalizar(spec.texto_da_secao(spec::PLANO));
        fatos.projetos_fora_do_plano = membros.iter().filter(|m| !m.principal && !plano.contains(&spec::normalizar(&m.nome))).map(|m| m.nome.clone()).collect();
    }
    Ok(gates::avaliar(task, spec, config, &fatos))
}

/// "003-login (em Revisar)", se a task de que esta depende ainda não terminou. Uma que
/// foi excluída não segura ninguém.
fn dependencia_aberta(projeto: &Path, task: &Task) -> Option<String> {
    let outra = armazem::ler_task(projeto, task.depende_de.as_deref()?).ok()?;
    (outra.etapa != Etapa::Concluida).then(|| format!("{} (em {})", outra.id, outra.etapa.nome()))
}

#[cfg(test)]
mod testes {
    use crate::fluxo::apoio::*;

    #[test]
    fn visao_da_task_traz_nomes_do_ambiente_sem_valores() {
        let p = ProjetoTeste::novo("ambiente");
        let id = criar_task(&p.0, "X").unwrap().task.id;
        salvar_ambiente(&p.0, None, "BASE_URL=http://h\nSENHA=s3gr3d0\n").unwrap();
        salvar_ambiente(&p.0, Some(&id), "BASE_URL=http://outro\n").unwrap();
        let v = abrir_task(&p.0, &id).unwrap();
        let senha = v.ambiente.iter().find(|n| n.nome == "SENHA").unwrap();
        assert!(senha.segredo && !senha.da_task);
        assert!(v.ambiente.iter().find(|n| n.nome == "BASE_URL").unwrap().da_task);
        let json = serde_json::to_string(&v).unwrap();
        assert!(!json.contains("s3gr3d0"), "o valor do segredo não vai para a tela da task");
        let a = ler_ambiente(&p.0, Some(&id)).unwrap();
        assert_eq!(a.herdadas, vec!["SENHA"]);
    }

    #[test]
    fn task_com_dois_projetos_ve_os_dois_e_o_plano_precisa_citar() {
        let p = ProjetoTeste::novo("multi");
        let outro = p.0.join("api");
        std::fs::create_dir_all(&outro).unwrap();
        let id = criar_task(&p.0, "Pedido com frete").unwrap().task.id;
        assert!(definir_projetos_da_task(&p.0, &id, vec![ProjetoDaTask { pasta: p.0.display().to_string(), papel: String::new() }]).is_err(), "o principal não entra de novo");
        let v = definir_projetos_da_task(&p.0, &id, vec![ProjetoDaTask { pasta: outro.display().to_string(), papel: "API".into() }]).unwrap();
        assert_eq!(v.projetos.len(), 1);
        assert_eq!(v.projetos[0].nome, "api");
        // No Planejar, o plano que não cita "api" ganha o aviso.
        p.mudar(&id, |t| t.etapa = Etapa::Planejar);
        let v = salvar_spec(&p.0, &id, "## Critérios de aceite\n- CA-01: Dado x, então y\n## Plano\nMudar o front.\n").unwrap();
        let aviso = v.gate.checagens.iter().find(|c| c.descricao.contains("todos os projetos")).unwrap();
        assert!(!aviso.ok && aviso.detalhe.contains("api"));
        let v = salvar_spec(&p.0, &id, "## Critérios de aceite\n- CA-01: Dado x, então y\n## Plano\nMudar o front e a API (CA-01).\n").unwrap();
        assert!(v.gate.checagens.iter().find(|c| c.descricao.contains("todos os projetos")).unwrap().ok);
    }

    #[test]
    fn task_de_workspace_olha_os_projetos_e_nao_a_pasta_dele() {
        let (api, app) = (ProjetoTeste::novo("ws-api"), ProjetoTeste::novo("ws-app"));
        for (p, comando) in [(&api, "exit 0"), (&app, "exit 3")] {
            armazem::gravar_config(&p.0, &ConfigProjeto { comando_teste: comando.into(), ..Default::default() }).unwrap();
        }
        let w = WorkspaceTeste::novo("Fluxo do workspace", &[&api.0, &app.0]);
        armazem::gravar(&armazem::arquivo_constituicao(&w.0), "## Artigos\n- Toda rota tem versão.\n\n## Arquivos protegidos\n- infra/**\n").unwrap();

        // Nasce com todos os projetos, e não dá para ficar sem nenhum.
        let v = criar_task(&w.0, "Frete grátis").unwrap();
        let id = v.task.id.clone();
        // Vista de um projeto, ela traz o que é dela: o custo, as perguntas e a data.
        let mut t = v.task.clone();
        let execucao = |ferramenta, custo_usd| Execucao {
            papel: Papel::Especificador, ferramenta, acao: "especificar".into(), em: agora(), modelo: String::new(), ok: true, custo_usd, tokens_entrada: 0, tokens_saida: 0, duracao_ms: 0, erro: String::new(),
        };
        t.execucoes = vec![execucao(Ferramenta::ClaudeCode, 0.5), execucao(Ferramenta::CopilotCli, 0.0)];
        t.nova_pergunta(Papel::Especificador, "Qual o limite?", "", vec![]);
        armazem::gravar_task(&w.0, &t).unwrap();
        let de_fora = multiprojeto::tasks_relacionadas(&std::env::temp_dir().join("crivo-sem-recentes"), &api.0);
        assert_eq!((de_fora.len(), de_fora[0].custo_usd, de_fora[0].custo_incompleto, de_fora[0].perguntas, &de_fora[0].criada_em), (1, 0.5, true, 1, &t.criada_em));
        armazem::gravar_task(&w.0, &v.task).unwrap();
        assert_eq!(v.projetos.len(), 2);
        assert!(v.comando_teste.contains("exit 0 · ") && v.comando_teste.ends_with("exit 3"), "{}", v.comando_teste);
        assert!(definir_projetos_da_task(&w.0, &id, vec![]).is_err());

        // Cada agente sabe que o código está nos projetos e recebe as regras de cada um.
        let membros = multiprojeto::membros(&w.0, &armazem::ler_task(&w.0, &id).unwrap());
        let bloco = multiprojeto::bloco_para_prompt(&membros);
        assert!(bloco.contains("workspace **Fluxo do workspace**") && !bloco.contains("mais de um projeto"), "{bloco}");
        // O CLI bloqueia o protegido do workspace dentro de cada projeto, e a pasta do workspace inteira.
        let bloqueios = multiprojeto::bloqueios_fora_do_principal(&membros);
        assert!(bloqueios.iter().any(|b| b.starts_with("Edit(//") && b.ends_with("/infra/**)")), "{bloqueios:?}");
        assert!(bloqueios.contains(&format!("Edit(/{}/**)", w.0.display())), "{bloqueios:?}");

        // Sem Git em nenhum projeto, a revisão avisa em vez de achar que nada mudou.
        assert!(multiprojeto::diff_combinado(&membros, 1000).is_err_and(|e| e.to_string().contains("Nenhum projeto da task")));

        // A verificação roda o teste de cada projeto.
        let v = rodar_verificacao(&w.0, &id, &Mudo).unwrap();
        let r = v.task.verificacao.unwrap();
        assert!(!r.ok && r.saida.contains("ws-api") && r.saida.contains("ws-app"), "{}", r.saida);

        // E a memória pode ir para um projeto só ou para o workspace.
        let mut t = armazem::ler_task(&w.0, &id).unwrap();
        t.etapa = Etapa::Concluida;
        armazem::gravar_task(&w.0, &t).unwrap();
        let item = |titulo: &str, destino: String| ItemMemoria { tipo: TipoMemoria::Decisao, titulo: titulo.into(), texto: "x".into(), motivo: String::new(), destino };
        assert!(gravar_memoria(&w.0, &id, &[item("Fora", std::env::temp_dir().display().to_string())]).is_err());
        gravar_memoria(&w.0, &id, &[item("Comum", String::new()), item("Só da API", api.0.display().to_string())]).unwrap();
        let da_api = armazem::ler_ou_vazio(&armazem::arquivo_decisoes(&api.0));
        assert!(da_api.contains("Só da API") && da_api.contains("(Fluxo do workspace)") && !da_api.contains("Comum"));
        assert!(workspace::decisoes_em_vigor(&app.0).contains("Comum (workspace Fluxo do workspace)"), "o que é do workspace vale no app");
        assert!(!workspace::decisoes_em_vigor(&app.0).contains("Só da API"));
    }

    /// Você muda o código fora do app: o gate percebe pelo conteúdo e diz o arquivo.
    #[cfg(not(windows))]
    #[test]
    fn mudanca_a_mao_trava_ate_rodar_de_novo() {
        let (p, id) = projeto_com_teste("a-mao");
        let soma = |texto: &str| std::fs::write(p.0.join("soma.txt"), texto).unwrap();
        let gate = || abrir_task(&p.0, &id).unwrap().gate;
        assert!(rodar_verificacao(&p.0, &id, &Mudo).unwrap().gate.passou);

        soma("errado\n");
        let g = gate();
        assert_eq!(g.checagens.iter().find(|c| !c.ok).unwrap().detalhe, "Mudou depois da verificação: soma.txt. Rode de novo.");
        assert!(!g.passou && g.falta_verificar && avancar(&p.0, &id, "").is_err());
        soma("certo\n");
        assert!(gate().passou, "de volta ao que os testes viram, sem rodar nada");
        // Parar os testes não vale como rodar, nem apaga o resultado anterior.
        soma("certo, de outro jeito\n");
        assert!(rodar_verificacao(&p.0, &id, &Gravador::parado()).is_err_and(|e| e.to_string().contains("continua como estava")));
        assert!(!gate().passou && p.task(&id).verificacao.is_some_and(|v| v.ok));
        assert!(rodar_verificacao(&p.0, &id, &Mudo).unwrap().gate.passou);
    }

    #[cfg(not(windows))]
    #[test]
    fn migracao_que_apaga_e_contrato_quebrado_travam() {
        let (p, id) = projeto_com_teste("riscos");
        let git = |args: &[&str]| assert!(std::process::Command::new("git").args(args).current_dir(&p.0).status().unwrap().success());
        let api = |campo: &str| format!("openapi: 3.0.0\npaths:\n  /a:\n    get:\n      responses:\n        \"200\":\n          content:\n            application/json:\n              schema: {{ type: object, properties: {{ {campo}: {{ type: string }}, id: {{ type: integer }} }} }}\n");
        std::fs::write(p.0.join("openapi.yaml"), api("nome")).unwrap();
        std::fs::create_dir_all(p.0.join("db")).unwrap();
        std::fs::write(p.0.join("db/001.sql"), "DROP TABLE antiga;\n").unwrap();
        git(&["add", "openapi.yaml", "db"]);
        git(&["-c", "user.name=T", "-c", "user.email=t@exemplo.com", "commit", "-q", "-m", "2"]);
        mudar_config(&p, |c| c.contrato_api = "./openapi.yaml".into());
        let falhas = || {
            let g = abrir_task(&p.0, &id).unwrap().gate;
            g.checagens.into_iter().filter(|c| !c.ok).map(|c| format!("{}: {}", c.descricao, c.detalhe)).collect::<Vec<_>>().join("\n")
        };
        assert!(!falhas().contains("migração") && !falhas().contains("contrato"), "o que já estava no Git não conta");

        std::fs::write(p.0.join("db/001.sql"), "DROP TABLE antiga;\nDELETE FROM logs;\n").unwrap();
        std::fs::write(p.0.join("db/002.sql"), "DROP TABLE clientes;\n").unwrap();
        std::fs::write(p.0.join("openapi.yaml"), api("titulo")).unwrap();
        let f = falhas();
        assert!(f.contains("db/002.sql (DROP TABLE clientes)") && f.contains("DELETE sem WHERE em logs") && !f.contains("antiga"), "{f}");
        assert!(f.contains("GET /a: resposta 200.nome saiu"), "{f}");
        std::fs::write(p.0.join("openapi.yaml"), "a: [").unwrap();
        assert!(falhas().contains("O contrato da API foi comparado"));
        // Foi de propósito: você diz por quê, e ela não trava mais.
        adiar_checagem(&p.0, &id, "Nenhuma migração apaga dados", TipoPendencia::Externa, "Tabelas sem uso.").unwrap();
        let g = abrir_task(&p.0, &id).unwrap().gate;
        assert!(g.checagens.iter().any(|c| c.descricao == "Nenhuma migração apaga dados" && c.nivel == crate::gates::Nivel::Aviso));
    }
}
