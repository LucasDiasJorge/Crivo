//! Os casos de uso do app: cada função pública aqui é uma ação do dev.
//!
//! Esta camada junta as peças (armazém, spec, gates, prompts, claude, saídas)
//! e não conhece o Tauri: recebe caminhos e valores simples, devolve dados.
//! Por isso dá para testar e reusar sem a janela. O `comandos.rs` é só a ponte.
//!
//! Padrão de quase toda função: **ler → validar → mudar → gravar → devolver a visão**.

use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::ambiente::{self, ArquivoDado, Variavel};
use crate::anexos::{self, Anexo};
use crate::armazem;
use crate::biblioteca::{self, Conceito};
use crate::claude;
use crate::conferido;
use crate::constituicao::{self, Constituicao};
use crate::copia;
use crate::diff::{self, ListaDiff};
use crate::exportar;
use crate::ferramentas;
use crate::equipe::{self, VisaoAgente};
use crate::erro::{Erro, Resultado};
use crate::erros_repetidos::{self, ErroRepetido};
use crate::gates::{self, Conferencia, Fatos, Gate, Nivel};
use crate::git;
use crate::memoria;
use crate::multiprojeto::{self, Membro};
use crate::modelo::{
    agora, AjusteCriterio, ConfigProjeto, DecisaoAchado, Etapa, Execucao, Interrompida, ItemMemoria, Marca, Nota, Papel, ProjetoDaTask, Proposta, Reject,
    RespostaPergunta, ResultadoCriterio, RodadaQa, SituacaoPergunta, StatusCriterio, Task, TipoDaTask, TipoPendencia, CONFERIDO_A_MAO, REJEITADO,
};
use crate::prompts::{self, Acao, Contexto, PartesDoSistema};
use crate::regra;
use crate::reinicio::{self, Reinicio};
use crate::rodando;
use crate::saidas;
use crate::piloto::{self, Passo};
use crate::scripts::{self, Playwright, Rodador};
use crate::scripts_da_task;
use crate::scripts_qa;
use crate::spec::{self, Criterio, CriterioEmCampos};
use crate::tags;
use crate::tentativas;
use crate::projeto::MODELO_CONSTITUICAO;
use crate::voltar_atras;
use crate::workspace;

const MODELO_SPEC: &str = include_str!("../modelos/spec.md");
const MODELO_SPEC_PEQUENA: &str = include_str!("../modelos/spec-pequena.md");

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
    /// As mudanças da task em texto (vazio antes de Implementar ou fora do Git). Só para
    /// quem ainda não conhece `mudancas`.
    pub diff_estatistica: String,
    pub comando_teste: String,
    /// Variáveis de ambiente da task: só nome, se é segredo e de onde vem (sem valor).
    pub ambiente: Vec<NomeVariavel>,
    /// O mesmo que `diff_estatistica`, arquivo por arquivo e em todos os projetos.
    pub mudancas: ListaDiff,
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
    /// Os outros projetos da task, com a branch e o que mudou em cada um.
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
    pub diff_estatistica: String,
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

/// Monta a visão a partir da task (lê a spec e avalia o gate).
fn visao(projeto: &Path, task: Task) -> Resultado<VisaoTask> {
    git::sem_repetir(|| montar_visao(projeto, task))
}

fn montar_visao(projeto: &Path, task: Task) -> Resultado<VisaoTask> {
    let membros = multiprojeto::membros(projeto, &task);
    let config = multiprojeto::config_da_task(&membros);
    let spec_md = armazem::ler_spec(projeto, &task.id)?;
    let spec = spec::analisar(&spec_md);
    let gate = avaliar_gate(projeto, &task, &spec, &config)?;
    let (da_task, _) = ambiente::analisar(&ambiente::ler_texto(projeto, Some(&task.id))?);
    let ambiente_da_task = ambiente::carregar(projeto, &task.id)?
        .into_iter()
        .map(|v| NomeVariavel { da_task: da_task.iter().any(|t| t.nome == v.nome), nome: v.nome, segredo: v.segredo })
        .collect();
    let dados = ambiente::listar_dados(projeto, Some(&task.id))?;
    // O diff só interessa depois que há código.
    let mudancas = if task.etapa >= Etapa::Implementar { diff::da_task(&membros, &voltar_atras::mudados_pelo_agente(projeto, &task.id)) } else { ListaDiff::default() };
    let projetos: Vec<VisaoProjetoDaTask> = task
        .projetos
        .iter()
        .map(|p| {
            let m = membros.iter().find(|m| !m.principal && m.casa == std::path::Path::new(&p.pasta));
            VisaoProjetoDaTask {
                pasta: p.pasta.clone(),
                nome: workspace::nome(std::path::Path::new(&p.pasta)),
                papel: p.papel.clone(),
                existe: m.is_some(),
                branch: m.and_then(|m| git::branch_atual(&m.pasta)),
                diff_estatistica: m.map(|m| mudancas.em_texto(&m.pasta)).unwrap_or_default(),
                comando_teste: m.map(|m| m.config.comando_teste.clone()).unwrap_or_default(),
            }
        })
        .collect();
    // O diff de um workspace é o dos projetos dele.
    let so_memoria = membros[0].so_memoria;
    let diff_estatistica = if so_memoria {
        projetos.iter().filter(|p| !p.diff_estatistica.trim().is_empty()).map(|p| format!("{}\n{}", p.nome, p.diff_estatistica.trim_end())).collect::<Vec<_>>().join("\n\n")
    } else {
        mudancas.em_texto(&membros[0].pasta)
    };
    let reinicio = reinicio::ultimo(projeto, &task, &spec_md);
    let erros_repetidos = if task.etapa == Etapa::Revisar {
        erros_repetidos::repetidos(projeto).into_iter().filter(|e| e.casos.iter().any(|c| c.task == task.id)).collect()
    } else {
        Vec::new()
    };
    let mexe_no_codigo = (Etapa::Implementar..=Etapa::Qa).contains(&task.etapa);
    Ok(VisaoTask {
        // O ponto de um reinício se desfaz junto dele, enquanto ele ainda puder.
        voltar_atras: if mexe_no_codigo && reinicio.is_none() { voltar_atras::ler(projeto, &task.id).map(|p| p.resumo()) } else { None },
        reinicio,
        codigo_inicial: voltar_atras::inicio(projeto, &task.id),
        comandos_qa: task
            .qa
            .last()
            .map(|q| q.resultados.iter().filter(|r| !r.script.is_empty()).map(|r| (r.id.clone(), scripts::comando_em(projeto, &membros[0].pasta, &task.id, scripts_qa::PASTA, &r.script))).collect())
            .unwrap_or_default(),
        pasta_dos_testes: membros[0].pasta.display().to_string(),
        erros_repetidos,
        destinos_da_memoria: destinos_da_memoria(projeto, &task),
        custo_usd: task.custo_total(),
        tokens: task.tokens_total(),
        branch: if so_memoria { None } else { git::branch_atual(&membros[0].pasta) },
        teto_usd: teto_da_task(&task, &config),
        checagens: {
            // Os testes, quando há, são sempre os últimos (`provas`).
            let provas = config.provas();
            let checagens = provas.len() - usize::from(!config.comando_teste.trim().is_empty());
            provas.into_iter().take(checagens).map(|c| c.nome).collect()
        },
        partes_seguintes: partes_seguintes(projeto, &task),
        branch_sugerida: copia::branch_sugerida(&task),
        branch_base: config.branch_base.clone(),
        criterios: spec.criterios,
        comando_teste: config.comando_teste,
        task,
        spec_md,
        gate,
        diff_estatistica,
        mudancas,
        ambiente: ambiente_da_task,
        dados,
        projetos,
    })
}

/// Avalia o gate com os fatos que só o disco sabe: arquivos protegidos alterados,
/// segredos no código e o que mudou desde cada conferência (em todos os projetos da
/// task, do Implementar ao QA), e os projetos que o plano não cita (no Planejar).
pub(crate) fn avaliar_gate(projeto: &Path, task: &Task, spec: &spec::Spec, config: &ConfigProjeto) -> Resultado<Gate> {
    let membros = multiprojeto::membros(projeto, task);
    // Num workspace, o comando de teste é o dos projetos.
    let config = if membros[0].so_memoria { &multiprojeto::config_da_task(&membros) } else { config };
    let mut fatos = if (Etapa::Implementar..=Etapa::Qa).contains(&task.etapa) {
        Fatos { mudancas: conferido::mudancas(&membros, task), ..multiprojeto::fatos(&membros, &ambiente::carregar(projeto, &task.id)?) }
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

/// A Constituição do projeto (vazia se o arquivo não existe).
fn ler_constituicao_do_projeto(projeto: &Path) -> Constituicao {
    constituicao::analisar(&armazem::ler_ou_vazio(&armazem::arquivo_constituicao(projeto)))
}

// ---------------------------------------------------------------------------
// Task: criar, abrir, editar a spec, andar pelas etapas
// ---------------------------------------------------------------------------

pub fn criar_task(projeto: &Path, titulo: &str) -> Resultado<VisaoTask> {
    let titulo = titulo.trim();
    if titulo.is_empty() {
        return Err(regra!("Dê um título à task."));
    }
    if !armazem::pasta_memoria(projeto).is_dir() {
        return Err(regra!("Prepare o projeto antes de criar tasks."));
    }
    let id = format!("{:03}-{}", armazem::proximo_numero(projeto), armazem::slug(titulo));
    let mut task = Task { id: id.clone(), titulo: titulo.to_string(), criada_em: agora(), ..Default::default() };
    task.registrar("Task criada.");
    // Task de workspace: começa com todos os projetos dele (dá para tirar na task).
    if let Some(w) = workspace::ler(projeto) {
        task.projetos = w.projetos.into_iter().filter(|p| Path::new(&p.pasta).is_dir()).collect();
    }
    armazem::gravar_spec(projeto, &id, &modelo_da_spec(&task))?;
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

/// A spec em branco do tamanho da task.
fn modelo_da_spec(task: &Task) -> String {
    let base = if task.pequena { MODELO_SPEC_PEQUENA } else { MODELO_SPEC };
    // As seções do tipo vêm antes dos critérios, que são tirados delas.
    let antes_dos_criterios = format!("{}## Critérios de aceite", task.tipo.secoes());
    base.replacen("## Critérios de aceite", &antes_dos_criterios, 1).replace("{{titulo}}", &task.titulo)
}

/// Muda o tipo da task. Com a spec ainda em branco, o modelo acompanha; com texto seu,
/// ela fica como está, e é o Especificador que passa a cobrar as seções do tipo.
pub fn definir_tipo(projeto: &Path, id: &str, tipo: TipoDaTask) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    if task.etapa != Etapa::Especificar {
        return Err(regra!("O tipo da task só muda em Especificar: volte para lá."));
    }
    if task.tipo != tipo {
        let em_branco = armazem::ler_spec(projeto, id)?.trim() == modelo_da_spec(&task).trim();
        task.tipo = tipo;
        task.registrar(format!("Tipo da task: {}.", tipo.nome()));
        if em_branco {
            armazem::gravar_spec(projeto, id, &modelo_da_spec(&task))?;
        }
        armazem::gravar_task(projeto, &task)?;
    }
    visao(projeto, task)
}

/// Grava um critério escrito em campos. `texto`: a spec como está no editor, para o que
/// você ainda não salvou não se perder. `criterio_id` vazio = um critério novo.
pub fn gravar_criterio(projeto: &Path, id: &str, texto: &str, criterio_id: &str, campos: &CriterioEmCampos) -> Resultado<VisaoTask> {
    if [&campos.dado, &campos.quando, &campos.entao].iter().any(|c| c.trim().is_empty()) {
        return Err(regra!("Preencha os três campos: dado, quando e então."));
    }
    let (nova, _) = spec::gravar_criterio(texto, criterio_id, campos);
    salvar_spec(projeto, id, &nova)
}

/// Uma parte de uma task dividida.
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct ParteDaTask {
    pub titulo: String,
    /// Os ids dos critérios que vão para ela.
    pub criterios: Vec<String>,
}

/// Divide a task: a primeira parte continua aqui, e cada uma das outras vira uma task,
/// que só vai para o código quando a anterior terminar. Sem IA: a spec é a mesma, e só
/// os critérios se repartem.
pub fn dividir_task(projeto: &Path, id: &str, partes: &[ParteDaTask]) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    if task.etapa != Etapa::Especificar {
        return Err(regra!("A task se divide em Especificar: volte para lá."));
    }
    let spec_md = armazem::ler_spec(projeto, id)?;
    let spec = spec::analisar(&spec_md);
    if partes.len() < 2 {
        return Err(regra!("Divida em ao menos duas partes."));
    }
    for (i, p) in partes.iter().enumerate() {
        if p.criterios.is_empty() {
            return Err(regra!("A parte {} está sem critério.", i + 1));
        }
        if i > 0 && p.titulo.trim().is_empty() {
            return Err(regra!("Dê um título à parte {}.", i + 1));
        }
    }
    for c in &spec.criterios {
        if partes.iter().filter(|p| p.criterios.contains(&c.id)).count() != 1 {
            return Err(regra!("{} precisa estar em uma parte, e só uma.", c.id));
        }
    }
    // As linhas de cada parte, numeradas de novo nas tasks novas (o QA e o plano de cada
    // uma falam dos critérios dela).
    let linhas = |p: &ParteDaTask, renumerar: bool| -> String {
        let deles = spec.criterios.iter().filter(|c| p.criterios.contains(&c.id));
        deles
            .enumerate()
            .map(|(i, c)| {
                let marca = if c.prova == spec::Prova::Livre { String::new() } else { format!(" [{}]", c.prova.marca()) };
                format!("- {}{marca}: {}", if renumerar { format!("CA-{:02}", i + 1) } else { c.id.clone() }, c.texto)
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let total = partes.len();
    let mut anterior = id.to_string();
    let mut fora = Vec::new();
    for (i, parte) in partes.iter().enumerate().skip(1) {
        let nova = criar_task(projeto, &parte.titulo)?.task;
        let nota = format!("Parte {} de {total} de {id}. Vem depois de {anterior}.", i + 1);
        let contexto = [spec.texto_da_secao("contexto"), nota.as_str()].iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join("\n\n");
        let titulo = format!("# {}", parte.titulo.trim());
        let com_titulo = spec_md.lines().map(|l| if l.starts_with("# ") { titulo.as_str() } else { l }).collect::<Vec<_>>().join("\n");
        let texto = spec::substituir_secao(&spec::substituir_secao(&com_titulo, "Contexto", &contexto), "Critérios de aceite", &linhas(parte, true));
        armazem::gravar_spec(projeto, &nova.id, &texto)?;
        let mut nova = Task { tipo: task.tipo, pequena: task.pequena, projetos: task.projetos.clone(), notas: task.notas.clone(), tags: task.tags.clone(), depende_de: Some(anterior), dividida: i + 1 < total, ..nova };
        nova.registrar(format!("Criada ao dividir {id}: parte {} de {total}.", i + 1));
        armazem::gravar_task(projeto, &nova)?;
        fora.push(format!("- {} (fica para {})", parte.titulo.trim(), nova.id));
        anterior = nova.id;
    }
    let mut texto = spec::substituir_secao(&spec_md, "Critérios de aceite", &linhas(&partes[0], false));
    let ja_fora = spec.texto_da_secao(spec::FORA_DO_ESCOPO);
    let ja_fora = if ja_fora.trim_matches(|c: char| c == '-' || c.is_whitespace()).is_empty() { "" } else { ja_fora };
    texto = spec::substituir_secao(&texto, "Fora do escopo", format!("{ja_fora}\n{}", fora.join("\n")).trim());
    armazem::gravar_spec(projeto, id, &texto)?;
    task.dividida = true;
    task.registrar(format!("Task dividida em {total}: o resto ficou em {} task(s) nova(s), em ordem.", total - 1));
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

/// Cria a branch da task (ou volta para ela) nos projetos dela.
pub fn criar_branch(projeto: &Path, id: &str, nome: &str, da_principal: bool) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    let feitos = copia::criar_branch(&multiprojeto::membros(projeto, &task), nome, da_principal)?;
    task.registrar(format!("Branch {} em {}.", nome.trim(), feitos.join(", ")));
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

/// Dá à task uma cópia do código só dela e prepara a pasta com o `comando_copia` de
/// cada projeto. Se a preparação falhar, a cópia fica: o erro diz o que rodar nela.
pub fn criar_copia(projeto: &Path, id: &str, nome: &str, ao_iniciar: impl Fn(u32), deve_parar: impl Fn() -> bool, mut ao_progresso: impl FnMut(String)) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    if task.etapa == Etapa::Concluida {
        return Err(regra!("A task já terminou: não precisa mais de uma cópia do código."));
    }
    ao_progresso("Criando a cópia do código…".into());
    task.copias = copia::criar(&multiprojeto::membros(projeto, &task), &task, nome)?;
    // O código que os agentes veem agora é outro.
    task.codigo_alterado_em = task.codigo_alterado_em.is_some().then(agora);
    task.registrar(format!("A task tem uma cópia do código, na branch {}: {}.", nome.trim(), task.copias[0].raiz));
    armazem::gravar_task(projeto, &task)?;
    let vars = ambiente::carregar(projeto, id)?;
    for m in multiprojeto::membros(projeto, &task).iter().filter(|m| m.casa != m.pasta && !m.config.comando_copia.trim().is_empty()) {
        if deve_parar() {
            break;
        }
        ao_progresso(format!("Preparando a cópia de {}: `{}`", m.nome, m.config.comando_copia));
        let v = crate::verificacao::rodar(&m.pasta, &m.config.comando_copia, &pares(&vars), &ao_iniciar)?;
        if !v.ok && !deve_parar() {
            let saida = crate::verificacao::final_do_texto(&ambiente::mascarar(&v.saida, &vars), 600);
            return Err(regra!("A cópia foi criada em {}, mas `{}` falhou nela. Rode de novo naquela pasta. Final da saída: {saida}", m.pasta.display(), m.config.comando_copia));
        }
    }
    visao(projeto, armazem::ler_task(projeto, id)?)
}

/// Tira a cópia do código. A branch fica, com os commits dela.
pub fn tirar_copia(projeto: &Path, id: &str) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    copia::tirar(&task.copias)?;
    if let Some(c) = task.copias.first() {
        let texto = format!("A cópia do código saiu. A branch {} continua.", c.branch);
        task.registrar(texto);
    }
    task.copias.clear();
    armazem::gravar_task(projeto, &task)?;
    voltar_atras::esquecer(projeto, id); // os retratos eram da pasta que saiu
    visao(projeto, task)
}

/// Leva os scripts do QA que passaram para uma pasta de testes do projeto.
pub fn exportar_scripts(projeto: &Path, id: &str, destino: &str) -> Resultado<exportar::Exportados> {
    let mut task = armazem::ler_task(projeto, id)?;
    if task.etapa != Etapa::Concluida {
        return Err(regra!("Os testes vão para o projeto no fim da task (etapa Concluída): antes disso, seria mais código para o QA conferir."));
    }
    if workspace::eh_workspace(projeto) {
        return Err(regra!("Os scripts de uma task de workspace rodam na pasta dele, e não na de um projeto: não dá para levá-los."));
    }
    copia::conferir(&task)?;
    let feito = exportar::exportar(projeto, &copia::pasta_do_codigo(projeto, &task), &task, destino)?;
    task.registrar(format!("{} teste(s) do QA levado(s) para {}.", feito.arquivos.len(), feito.pasta));
    armazem::gravar_task(projeto, &task)?;
    Ok(feito)
}

/// Marca (ou desmarca) a task como pequena: spec curta e sem a etapa Planejar.
/// Só no começo, porque depois a etapa que ela pula já passou (ou já faz falta).
pub fn definir_pequena(projeto: &Path, id: &str, pequena: bool) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    if task.etapa != Etapa::Especificar {
        return Err(regra!("O tamanho da task só muda em Especificar: volte para lá."));
    }
    if task.pequena != pequena {
        // Com a spec ainda em branco, o modelo acompanha; o que você escreveu fica.
        let em_branco = armazem::ler_spec(projeto, id)?.trim() == modelo_da_spec(&task).trim();
        task.pequena = pequena;
        task.registrar(if pequena { "Task pequena: sem a etapa Planejar." } else { "Voltou a ser uma task completa, com a etapa Planejar." });
        if em_branco {
            armazem::gravar_spec(projeto, id, &modelo_da_spec(&task))?;
        }
        armazem::gravar_task(projeto, &task)?;
    }
    visao(projeto, task)
}

/// Troca as tags da task. São suas, para achar e filtrar: não vão para os agentes.
pub fn definir_tags(projeto: &Path, id: &str, novas: &[String]) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    task.tags = tags::arrumar(projeto, novas);
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

pub fn abrir_task(projeto: &Path, id: &str) -> Resultado<VisaoTask> {
    visao(projeto, armazem::ler_task(projeto, id)?)
}

/// Grava o texto da spec. Se o plano mudou depois de aprovado, a aprovação cai:
/// você aprovou outro plano.
pub fn salvar_spec(projeto: &Path, id: &str, texto: &str) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    let antes = spec::analisar(&armazem::ler_spec(projeto, id)?);
    let depois = spec::analisar(texto);
    armazem::gravar_spec(projeto, id, texto)?;
    if task.plano_aprovado && antes.texto_da_secao(spec::PLANO) != depois.texto_da_secao(spec::PLANO) {
        task.plano_aprovado = false;
        task.registrar("O plano mudou: aprovação retirada.");
        armazem::gravar_task(projeto, &task)?;
    }
    visao(projeto, task)
}

pub fn aprovar_plano(projeto: &Path, id: &str, aprovado: bool) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    task.plano_aprovado = aprovado;
    task.registrar(if aprovado { "Plano aprovado." } else { "Aprovação do plano retirada." });
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

/// Vai para a próxima etapa. Sem passar no gate, só com justificativa (que fica
/// no histórico: pular um gate é uma decisão sua, e fica registrada).
pub fn avancar(projeto: &Path, id: &str, justificativa: &str) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    let proxima = task.proxima_etapa().ok_or_else(|| regra!("A task já está concluída."))?;
    let spec = spec::analisar(&armazem::ler_spec(projeto, id)?);
    let gate = avaliar_gate(projeto, &task, &spec, &armazem::ler_config(projeto))?;

    if gate.passou {
        task.registrar(format!("{} → {}.", task.etapa.nome(), proxima.nome()));
    } else {
        if justificativa.trim().is_empty() {
            return Err(regra!("O gate de {} não passou. Para avançar mesmo assim, escreva o motivo.", task.etapa.nome()));
        }
        let falhas: Vec<String> = gate.checagens.iter().filter(|c| !c.ok && c.nivel == Nivel::Bloqueia).map(|c| c.descricao.clone()).collect();
        task.registrar(format!(
            "{} → {} SEM passar no gate ({}). Motivo: {}",
            task.etapa.nome(),
            proxima.nome(),
            falhas.join("; "),
            justificativa.trim()
        ));
    }
    // Proposta é da etapa: não faz sentido levá-la para a próxima.
    if task.proposta.take().is_some() {
        task.registrar("Proposta pendente descartada ao avançar.");
    }
    task.etapa = proxima;
    armazem::gravar_task(projeto, &task)?;
    if proxima == Etapa::Concluida {
        voltar_atras::esquecer(projeto, id); // o código agora é com você e o Git
    }
    visao(projeto, task)
}

pub fn voltar(projeto: &Path, id: &str) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    let anterior = task.etapa_anterior().ok_or_else(|| regra!("A task já está na primeira etapa."))?;
    task.registrar(format!("Voltou de {} para {}.", task.etapa.nome(), anterior.nome()));
    task.proposta = None;
    task.etapa = anterior;
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

/// Volta a task direto para uma etapa anterior (clicando na barra de etapas),
/// com uma linha só no histórico. As etapas seguintes vão precisar passar de
/// novo pelos seus gates.
pub fn voltar_para(projeto: &Path, id: &str, etapa: Etapa) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    if etapa >= task.etapa {
        return Err(regra!("Só dá para voltar para uma etapa anterior à atual ({}).", task.etapa.nome()));
    }
    if task.pequena && etapa == Etapa::Planejar {
        return Err(regra!("Uma task pequena não tem a etapa Planejar. Volte para Especificar e desmarque \"Task pequena\"."));
    }
    task.registrar(format!("Voltou de {} para {}.", task.etapa.nome(), etapa.nome()));
    task.proposta = None;
    task.etapa = etapa;
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

/// Reinicia a partir de `etapa` (`reinicio.rs`): a task volta para lá, e o que ela e as
/// seguintes produziram sai. Desde Especificar, é a task inteira. Dá para desfazer.
///
/// `com_codigo`: os arquivos que o Desenvolvedor mudou voltam ao que eram antes dele.
/// `spec_do_zero`: a spec volta ao modelo em branco (só desde Especificar).
pub fn reiniciar(projeto: &Path, id: &str, etapa: Etapa, com_codigo: bool, spec_do_zero: bool) -> Resultado<VisaoTask> {
    let antes = armazem::ler_task(projeto, id)?;
    if etapa > antes.etapa {
        return Err(regra!("{} ainda não foi feita: não há o que reiniciar.", etapa.nome()));
    }
    if etapa == Etapa::Concluida || (antes.pequena && etapa == Etapa::Planejar) {
        return Err(regra!("Esta task não recomeça em {}: escolha outra etapa.", etapa.nome()));
    }
    if com_codigo && etapa > Etapa::Implementar {
        return Err(regra!("O código só volta reiniciando em Implementar ou antes."));
    }
    let spec = armazem::ler_spec(projeto, id)?;
    let mut task = antes.clone();
    reinicio::limpar(&mut task, etapa);
    let spec_nova = if spec_do_zero && etapa == Etapa::Especificar {
        // Sem os critérios, as respostas e os rejects não têm mais a que se referir.
        task.perguntas.clear();
        task.rejects.clear();
        modelo_da_spec(&task)
    } else if etapa <= Etapa::Planejar && !spec::analisar(&spec).texto_da_secao(spec::PLANO).is_empty() {
        spec::substituir_secao(&spec, "Plano", "")
    } else {
        spec.clone()
    };
    task.registrar(if etapa == Etapa::Especificar { "Task reiniciada.".to_string() } else { format!("Reiniciada a partir de {}.", etapa.nome()) });

    // O código primeiro: se ele não puder voltar, nada muda.
    let mut voltaram = 0;
    if com_codigo {
        copia::conferir(&antes)?;
        let pastas: Vec<PathBuf> = multiprojeto::membros(projeto, &antes).into_iter().filter(|m| !m.so_memoria).map(|m| m.pasta).collect();
        voltaram = voltar_atras::voltar_ao_inicio(projeto, id, &pastas, antes.implementacao.clone())?;
        task.codigo_alterado_em = None;
        task.registrar(format!("O código voltou ao que era antes da implementação: {voltaram} arquivo(s)."));
    }
    reinicio::gravar(projeto, antes, spec, &task, &spec_nova, voltaram > 0)?;
    visao(projeto, task)
}

/// Desfaz o último reinício, se nada aconteceu depois dele.
pub fn desfazer_reinicio(projeto: &Path, id: &str) -> Resultado<VisaoTask> {
    let task = armazem::ler_task(projeto, id)?;
    let spec = armazem::ler_spec(projeto, id)?;
    let antes = reinicio::desfazer(projeto, &task, &spec, |com_codigo| voltar_atras::desfazer_volta_ao_inicio(projeto, id, com_codigo))?;
    visao(projeto, antes.ok_or_else(|| regra!("Não dá mais para desfazer o reinício: a task já andou depois dele."))?)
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

// ---------------------------------------------------------------------------
// Agentes de IA
// ---------------------------------------------------------------------------

/// Roda um agente para a ação pedida e aplica a resposta na task.
///
/// Os dois parâmetros genéricos são closures do `comandos.rs`: uma anota o PID
/// (para o botão Parar), a outra manda cada linha de progresso para a tela.
// Oito parâmetros: os três últimos são os "ganchos" (PID, parar, progresso).
// Agrupá-los num struct genérico deixaria a assinatura mais difícil de ler.
#[allow(clippy::too_many_arguments)]
pub fn executar(
    projeto: &Path,
    dir_app: &Path,
    id: &str,
    acao: Acao,
    instrucao: &str,
    ao_iniciar: impl Fn(u32),
    deve_parar: impl Fn() -> bool,
    ao_progresso: impl FnMut(String),
) -> Resultado<VisaoTask> {
    let task = armazem::ler_task(projeto, id)?;
    if !acao.vale_em(task.etapa) {
        return Err(regra!("Esta ação é da etapa {}; a task está em {}.", acao.etapa().nome(), task.etapa.nome()));
    }
    let membros = multiprojeto::membros(projeto, &task);
    let config = multiprojeto::config_da_task(&membros);
    let spec_md = armazem::ler_spec(projeto, id)?;
    let spec = spec::analisar(&spec_md);
    conferir_pre_condicoes(acao, &task, &spec)?;
    copia::conferir(&task)?;
    let teto = teto_da_task(&task, &config);
    if teto > 0.0 && task.custo_total() >= teto {
        return Err(regra!("A task já gastou US$ {:.2}, e o teto dela é US$ {teto:.2}. Libere mais para continuar.", task.custo_total()));
    }
    if acao == Acao::Scripts && instrucao.trim().is_empty() {
        return Err(regra!("Diga o que o script tem que fazer."));
    }
    if membros.iter().all(|m| m.so_memoria) {
        return Err(regra!("Nenhuma pasta dos projetos desta task existe neste PC: confira em Projetos › Gerenciar."));
    }

    // O código que o Revisor e o QA vão ver: é para ele que o resultado vale.
    let conferencia = match acao {
        Acao::Revisar => Some((Conferencia::Revisao, conferido::antes(&membros))),
        Acao::Qa | Acao::RetestarQa => Some((Conferencia::Qa, conferido::antes(&membros))),
        _ => None,
    };
    let diff = if acao.precisa_diff() { Some(multiprojeto::diff_combinado(&membros, config.limite_diff)?) } else { None };
    if acao == Acao::Revisar && diff.as_ref().map(|d| d.texto.trim().is_empty() && d.novos.is_empty()).unwrap_or(true) {
        return Err(regra!("Não há mudanças para revisar (diff vazio contra `{}`).", config.branch_base));
    }

    let papel = acao.papel();
    let perfil = equipe::perfil(papel);
    let ajustes = equipe::config_de(papel, &config);
    // Uma ação pode ter o seu modelo: um barato para corrigir teste, um forte para implementar.
    let (modelo, esforco) = ajustes.para_a_acao(acao.id());
    let sistema = montar_sistema(projeto, dir_app, papel, &config);
    let decisoes = workspace::decisoes_em_vigor(projeto);
    // Ambiente: os nomes vão para o prompt; os valores, só para o processo de quem testa.
    let vars = ambiente::carregar(projeto, id)?;
    // O chat do VS Code já está aberto: as variáveis não chegam até ele (nem os nomes vão).
    let vscode = ajustes.ferramenta == crate::modelo::Ferramenta::CopilotVscode;
    let nomes: Vec<String> = if vscode { Vec::new() } else { vars.iter().map(|v| v.nome.clone()).collect() };
    let dados: Vec<String> = ambiente::listar_dados(projeto, Some(id))?.into_iter().map(|d| d.caminho).collect();
    let bloco_projetos = multiprojeto::bloco_para_prompt(&membros);
    // QA com o projeto no ar: o app sobe antes e derruba no fim (Drop do `no_ar`).
    let mut ao_progresso = ao_progresso;
    let qa = &config.qa_rodando;
    let testando = matches!(acao, Acao::Qa | Acao::RetestarQa);
    let codigo = &membros[0].pasta;
    let no_ar = if testando { subir_para_o_qa(codigo, &config, &vars, &deve_parar, &mut ao_progresso)? } else { None };
    let playwright = Playwright::achar(projeto, &membros, &qa.url);
    let scripts = match acao {
        _ if testando => prompts::bloco_scripts(&task, playwright.is_some()),
        // Aqui os nomes vão sempre: quem recebe os valores é o script, rodado pelo app.
        Acao::Scripts => prompts::bloco_scripts_da_task(&task, &vars.iter().map(|v| v.nome.clone()).collect::<Vec<_>>()),
        _ => String::new(),
    };
    let navegador = rodando::Navegador::escolher(qa, no_ar.is_some(), ajustes.ferramenta);
    let navegador_do_app = navegador == rodando::Navegador::DoApp;
    let bloco_no_ar = no_ar.as_ref().map(|n| rodando::bloco_para_prompt(n, navegador)).unwrap_or_default();
    // As regras de negócio mapeadas (no máximo 40 linhas: vão em toda execução).
    let regras = regras_de_negocio(&membros, 40);
    let tipos_de_erro = if acao == Acao::Revisar { erros_repetidos::tipos_usados(projeto) } else { Vec::new() };
    let ctx = Contexto {
        task: &task,
        spec_md: &spec_md,
        spec: &spec,
        config: &config,
        decisoes: &decisoes,
        diff: diff.as_ref(),
        instrucao,
        variaveis: &nomes,
        dados: &dados,
        projetos: &bloco_projetos,
        regras_de_negocio: &regras,
        qa_rodando: &bloco_no_ar,
        scripts: &scripts,
        tipos_de_erro: &tipos_de_erro,
    };
    // Bloqueios do CLI: os comandos de Git proibidos + o que a Constituição protege.
    let negar = equipe::PROIBIDOS
        .iter()
        .map(|s| s.to_string())
        .chain(constituicao::regras_de_bloqueio(&multiprojeto::constituicao_do_principal(&membros)))
        .chain(multiprojeto::bloqueios_fora_do_principal(&membros))
        .collect();

    // O QA experimenta os scripts no mesmo ambiente em que o app vai rodá-los.
    let mut ambiente_do_agente = if perfil.recebe_ambiente && !vscode { pares(&vars) } else { Vec::new() };
    if testando && !vscode {
        ambiente_do_agente.splice(0..0, scripts::AMBIENTE_FIXO.iter().map(|(k, v)| (k.to_string(), v.to_string())));
    }

    let pedido = claude::Pedido {
        pasta: codigo.clone(),
        executavel: config.executavel_claude.clone(),
        modelo: modelo.clone(),
        esforco,
        sistema: sistema.texto,
        mensagem: prompts::mensagem(acao, &ctx),
        ferramentas: perfil.ferramentas.iter().map(|s| s.to_string()).collect(),
        negar,
        edita: perfil.edita_codigo,
        schema: minificar(perfil.schema)?,
        ambiente: ambiente_do_agente,
        // Os workspaces entram para o agente ler o CLAUDE.md e os anexos deles.
        diretorios_extras: multiprojeto::pastas_extras(&membros).into_iter().chain(workspace::do_projeto(projeto)).collect(),
        mcp: if navegador_do_app { Some(rodando::mcp_navegador(qa, &armazem::pasta_task(projeto, id)?.join("evidencias"))) } else { None },
        permitir_extra: if navegador_do_app { vec!["mcp__playwright".into()] } else { Vec::new() },
    };
    // O código como está agora, para dar para desfazer. Sem ele a execução segue.
    let retrato = if perfil.edita_codigo {
        let pastas: Vec<PathBuf> = membros.iter().filter(|m| !m.so_memoria).map(|m| m.pasta.clone()).collect();
        voltar_atras::antes(projeto, id, &pastas).unwrap_or_else(|e| {
            ao_progresso(format!("Não vai dar para desfazer esta execução: {e}"));
            None
        })
    } else {
        None
    };
    // Onde o chat do VS Code grava a resposta (as outras ferramentas não usam).
    let arquivo_resposta = armazem::pasta_task(projeto, id)?.join(format!(".resposta-{}.json", acao.id()));
    // Tudo o que volta passa pela máscara: o valor de um segredo vira ‹NOME›.
    let mut passos = Passos::default();
    let teto = teto_da_task(&task, &config);
    let ja_gasto = task.custo_total();
    let mut resultado = com_novas_tentativas(
        config.tentativas,
        pedido,
        perfil.edita_codigo.then_some(acao),
        &deve_parar,
        &mut ao_progresso,
        &mut passos,
        |gasto| teto > 0.0 && ja_gasto + gasto >= teto,
        |pedido, contar| {
            let resultado = ferramentas::executar(ajustes.ferramenta, pedido, &arquivo_resposta, &ao_iniciar, &deve_parar, |linha| contar(ambiente::mascarar(&linha, &vars)));
            resultado.map(|mut s| {
                if let Some(valor) = s.estruturado.as_mut() {
                    ambiente::mascarar_json(valor, &vars);
                }
                s.texto = ambiente::mascarar(&s.texto, &vars);
                s.erro = ambiente::mascarar(&s.erro, &vars);
                s
            })
        },
    );
    // Quem dá o resultado do QA é o app, rodando os scripts com o projeto no ar.
    if let (true, Ok(claude::Saida { ok: true, estruturado: Some(valor), .. })) = (testando, &mut resultado) {
        let rodador = Rodador { projeto, codigo, playwright, task_id: id, vars: &vars, ao_iniciar: &ao_iniciar, deve_parar: &deve_parar };
        rodador.conferir_resposta(valor, &spec, task.qa.last(), acao == Acao::RetestarQa, &mut ao_progresso);
    }
    // Os scripts pedidos viram arquivo. Se um não servir, nada entra na task.
    let mut problema_ao_gravar = None;
    if let (Acao::Scripts, Ok(claude::Saida { ok: true, estruturado: Some(valor), .. })) = (acao, &mut resultado) {
        let rodador = Rodador { projeto, codigo, playwright: None, task_id: id, vars: &vars, ao_iniciar: &ao_iniciar, deve_parar: &deve_parar };
        problema_ao_gravar = scripts_da_task::gravar_resposta(&rodador, valor, &mut ao_progresso).err();
    }
    // O QA terminou: o projeto sai do ar agora.
    drop(no_ar);

    // Relê a task e a spec: enquanto a IA trabalhava, você pode ter mudado algo
    // (decidido um achado, editado a spec). Aplicamos a resposta sobre o atual.
    let mut task = armazem::ler_task(projeto, id)?;
    let spec = spec::analisar(&armazem::ler_spec(projeto, id)?);
    let primeira = task.codigo_alterado_em.is_none();
    if perfil.edita_codigo {
        // Mesmo que falhe no meio, o Desenvolvedor pode ter mexido no código.
        task.codigo_alterado_em = Some(agora());
    }
    let relato_antes = task.implementacao.clone();
    let perguntas_antes = task.perguntas.len();
    // Vale também quando a execução falha ou é parada: ela pode ter mudado algo.
    let em_antes = voltar_atras::ler(projeto, id).map(|p| p.em);
    let guardar_retrato = |task: &Task, ao_progresso: &mut dyn FnMut(String)| {
        if let Some(r) = retrato {
            if let Err(e) = r.guardar(projeto, id, acao.id(), relato_antes, task.implementacao.clone(), primeira) {
                ao_progresso(format!("Não vai dar para desfazer esta execução: {e}"));
            }
        }
    };
    // O que ela deixou pela metade, para a próxima continuar dali. Só de quem mexe no
    // código: os outros não deixam nada na pasta.
    let anotar_interrompida = |task: &mut Task, motivo: String| {
        if !perfil.edita_codigo {
            return Ok(());
        }
        let arquivos = voltar_atras::ler(projeto, id).filter(|p| Some(&p.em) != em_antes.as_ref()).map(|p| p.resumo().arquivos).unwrap_or_default();
        let motivo = if deve_parar() { "o dev parou".to_string() } else { motivo };
        task.interrompida = Some(Interrompida { acao: acao.id().into(), em: agora(), motivo, passos: passos.ultimos(), arquivos });
        armazem::gravar_task(projeto, task)
    };

    let saida = match resultado {
        Ok(s) => s,
        Err(e) => {
            task.registrar(format!("{} não rodou: {e}", perfil.nome));
            armazem::gravar_task(projeto, &task)?;
            guardar_retrato(&task, &mut ao_progresso);
            anotar_interrompida(&mut task, e.to_string())?;
            return Err(e);
        }
    };

    let mut execucao = Execucao {
        papel,
        ferramenta: ajustes.ferramenta,
        acao: acao.id().into(),
        em: agora(),
        modelo,
        ok: saida.ok,
        custo_usd: saida.custo_usd,
        tokens_entrada: saida.tokens_entrada,
        tokens_saida: saida.tokens_saida,
        duracao_ms: saida.duracao_ms,
        erro: saida.erro.clone(),
    };

    let mut falha: Option<Erro> = None;
    match (&saida.estruturado, saida.ok) {
        (Some(valor), true) => match problema_ao_gravar.map_or_else(|| saidas::aplicar(acao, valor, &mut task, &spec), Err) {
            Ok(frase) => task.registrar(frase),
            Err(e) => {
                execucao.ok = false;
                execucao.erro = e.to_string();
                task.registrar(format!("{}: {e}", perfil.nome));
                falha = Some(e);
            }
        },
        _ => {
            let motivo = if !saida.erro.is_empty() {
                saida.erro.clone()
            } else if !saida.texto.trim().is_empty() {
                // Respondeu em texto livre em vez do JSON: mostra o começo.
                let inicio: String = saida.texto.chars().take(200).collect();
                format!("respondeu fora do formato pedido: \"{}\"", inicio.trim())
            } else {
                "a resposta não veio no formato pedido".to_string()
            };
            task.registrar(format!("{} não entregou: {motivo}", perfil.nome));
            falha = Some(regra!("O {} não entregou a resposta: {motivo}", perfil.nome));
        }
    }
    task.execucoes.push(execucao);
    if let (Some((qual, antes)), None) = (conferencia, &falha) {
        antes.guardar(&membros, &task, qual);
    }
    if falha.is_none() && perfil.edita_codigo {
        task.interrompida = None;
    }
    armazem::gravar_task(projeto, &task)?;
    guardar_retrato(&task, &mut ao_progresso);
    if let Some(e) = falha {
        // Terminou, mas respondeu errado: não há de onde continuar.
        if !saida.ok {
            anotar_interrompida(&mut task, saida.erro)?;
        }
        return Err(e);
    }
    // Se ele parou para perguntar, a pergunta não espera os testes.
    let perguntou = task.perguntas.len() > perguntas_antes;
    let provas = config.provas();
    if perfil.edita_codigo && !perguntou && !provas.is_empty() {
        let comandos = provas.into_iter().map(|p| p.comando).collect::<Vec<_>>().join(" · ");
        task = conferir_o_desenvolvedor(projeto, task, &comandos, &vars, &ao_iniciar, &deve_parar, &mut ao_progresso)?;
    }
    visao(projeto, task)
}

/// O piloto automático: faz o próximo passo enquanto os gates passam e para no
/// primeiro que precisa de você (piloto.rs diz qual é). O motivo fica no histórico.
pub fn seguir_sozinho(projeto: &Path, dir_app: &Path, id: &str, ao_iniciar: impl Fn(u32), deve_parar: impl Fn() -> bool, mut ao_progresso: impl FnMut(String)) -> Resultado<VisaoTask> {
    let mut feitos: Vec<Passo> = Vec::new();
    let encerrar = |motivo: &str| -> Resultado<VisaoTask> {
        let mut task = armazem::ler_task(projeto, id)?;
        task.registrar(format!("Piloto automático parou: {motivo}."));
        armazem::gravar_task(projeto, &task)?;
        visao(projeto, task)
    };
    loop {
        if deve_parar() {
            return encerrar("você parou");
        }
        let task = armazem::ler_task(projeto, id)?;
        let spec = spec::analisar(&armazem::ler_spec(projeto, id)?);
        let gate = avaliar_gate(projeto, &task, &spec, &armazem::ler_config(projeto))?;
        let passo = match piloto::proximo(&task, &gate, !spec.texto_da_secao(spec::PLANO).is_empty(), &feitos) {
            Ok(p) => p,
            Err(motivo) => {
                ao_progresso(format!("Piloto automático parou: {motivo}."));
                return encerrar(motivo);
            }
        };
        let resultado = match passo {
            Passo::Avancar => {
                let v = avancar(projeto, id, "")?;
                ao_progresso(format!("O gate passou: agora em {}.", v.task.etapa.nome()));
                Ok(v)
            }
            Passo::Rodar(acao) => {
                ao_progresso(format!("Próximo passo: {}.", equipe::perfil(acao.papel()).nome));
                executar(projeto, dir_app, id, acao, "", &ao_iniciar, &deve_parar, &mut ao_progresso)
            }
            Passo::Verificar => {
                ao_progresso("Próximo passo: rodar a verificação.".into());
                rodar_verificacao(projeto, id, &ao_iniciar, &deve_parar)
            }
            Passo::RepetirScripts => {
                ao_progresso("Próximo passo: rodar de novo os scripts do QA.".into());
                rodar_scripts_qa(projeto, id, "", &ao_iniciar, &deve_parar, &mut ao_progresso)
            }
        };
        if let Err(e) = resultado {
            encerrar(if deve_parar() { "você parou" } else { "o último passo falhou" })?;
            return Err(e);
        }
        if passo != Passo::Avancar {
            feitos.push(passo);
        }
    }
}

/// Os últimos passos que o agente mostrou.
#[derive(Default)]
struct Passos(VecDeque<String>);

impl Passos {
    const GUARDA: usize = 12;

    fn anotar(&mut self, linha: &str) {
        if self.0.len() == Self::GUARDA {
            self.0.pop_front();
        }
        self.0.push_back(linha.chars().take(200).collect::<String>().replace('\n', " "));
    }

    fn ultimos(&self) -> Vec<String> {
        self.0.iter().cloned().collect()
    }
}

/// Roda o pedido e, se ele cair por algo que passa com o tempo (tentativas.rs), espera
/// e tenta de novo. O que as tentativas que falharam gastaram entra na conta. `retomar`:
/// a ação, se o agente mexe no código e a próxima tentativa deve continuar dali.
// Oito parâmetros: a política, o pedido e os ganchos da execução.
#[allow(clippy::too_many_arguments)]
fn com_novas_tentativas(
    tentativas: u32,
    pedido: claude::Pedido,
    retomar: Option<Acao>,
    deve_parar: &dyn Fn() -> bool,
    ao_progresso: &mut dyn FnMut(String),
    passos: &mut Passos,
    passou_do_teto: impl Fn(f64) -> bool,
    rodar: impl Fn(claude::Pedido, &mut dyn FnMut(String)) -> Resultado<claude::Saida>,
) -> Resultado<claude::Saida> {
    let mut perdido = claude::Saida::default();
    let mut n = 0;
    loop {
        let mut desta_vez = pedido.clone();
        if let (Some(acao), 1..) = (retomar, n) {
            let i = Interrompida { acao: acao.id().into(), motivo: "a conexão com o serviço caiu".into(), passos: passos.ultimos(), ..Default::default() };
            desta_vez.mensagem.push_str(&format!("\n{}", prompts::bloco_interrompida(&i)));
        }
        let mut contar = |linha: String| {
            passos.anotar(&linha);
            ao_progresso(linha);
        };
        let resultado = rodar(desta_vez, &mut contar).map(|mut s| {
            s.custo_usd += perdido.custo_usd;
            s.tokens_entrada += perdido.tokens_entrada;
            s.tokens_saida += perdido.tokens_saida;
            s.duracao_ms += perdido.duracao_ms;
            s
        });
        let erro = match &resultado {
            Ok(s) if s.ok => return resultado,
            Ok(s) => format!("{}\n{}", s.erro, s.texto),
            Err(e) => e.to_string(),
        };
        let Some(motivo) = tentativas::motivo(&erro) else { return resultado };
        n += 1;
        if n > tentativas.min(tentativas::MAXIMO) || deve_parar() {
            return resultado;
        }
        if let Ok(s) = &resultado {
            perdido = claude::Saida { estruturado: None, ..s.clone() };
        }
        if passou_do_teto(perdido.custo_usd) {
            return resultado;
        }
        let Some(espera) = tentativas::espera(motivo, n, chrono::Local::now().timestamp()) else {
            ao_progresso(format!("{}. Falta mais de uma hora para voltar: peça de novo depois.", motivo.texto()));
            return resultado;
        };
        ao_progresso(format!("{}. Tento de novo em {} ({n} de {tentativas}).", motivo.texto(), tentativas::por_extenso(espera)));
        // Os testes não esperam de verdade.
        let espera = if cfg!(test) { std::time::Duration::from_millis(1) } else { espera };
        if !tentativas::esperar(espera, deve_parar) {
            return resultado;
        }
        ao_progresso("Tentando de novo.".into());
    }
}

/// O teto de gasto que vale para a task (0 = sem teto).
fn teto_da_task(task: &Task, config: &ConfigProjeto) -> f64 {
    if config.teto_usd <= 0.0 {
        return 0.0; // você tirou o teto do projeto: o que liberou aqui perde o sentido
    }
    task.teto_usd.unwrap_or(config.teto_usd).max(config.teto_usd)
}

/// Libera mais gasto só para esta task.
pub fn liberar_teto(projeto: &Path, id: &str, teto_usd: f64) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    if !teto_usd.is_finite() || teto_usd <= task.custo_total() {
        return Err(regra!("O novo teto precisa ser maior que o que a task já gastou (US$ {:.2}).", task.custo_total()));
    }
    task.teto_usd = Some(teto_usd);
    task.registrar(format!("Teto de gasto da task: US$ {teto_usd:.2}."));
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

/// A próxima execução começa do zero, sem saber da que parou no meio.
pub fn esquecer_interrompida(projeto: &Path, id: &str) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    task.interrompida = None;
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

/// O Desenvolvedor mudou o código: o app roda os testes do projeto na hora, sem IA,
/// em vez de acreditar que ele rodou. O que ele fez já está gravado: se os testes não
/// rodarem, ou se você parar, o gate pede para rodar de novo.
fn conferir_o_desenvolvedor(
    projeto: &Path,
    task: Task,
    comando: &str,
    vars: &[Variavel],
    ao_iniciar: &impl Fn(u32),
    deve_parar: &impl Fn() -> bool,
    ao_progresso: &mut impl FnMut(String),
) -> Resultado<Task> {
    if deve_parar() {
        return Ok(task);
    }
    ao_progresso(format!("Rodando os testes do projeto: `{comando}`"));
    match verificar(projeto, &task.id, vars, ao_iniciar, deve_parar) {
        Ok(Some(conferida)) => {
            let passou = conferida.verificacao.as_ref().is_some_and(|v| v.ok);
            ao_progresso(if passou { "Os testes do projeto passaram." } else { "Os testes do projeto falharam." }.into());
            return Ok(conferida);
        }
        Ok(None) => ao_progresso("Você parou os testes do projeto: o gate vai pedir para rodar de novo.".into()),
        Err(e) => ao_progresso(format!("Os testes do projeto não rodaram: {e}")),
    }
    // Relê: durante os testes, você pode ter mudado algo na task.
    armazem::ler_task(projeto, &task.id)
}

/// Desfaz a última execução do Desenvolvedor (ou refaz a que foi desfeita): o código
/// e o relato voltam. O gate pede para conferir de novo, porque o código é outro.
pub fn desfazer_execucao(projeto: &Path, id: &str, refazer: bool) -> Resultado<VisaoTask> {
    let etapa = armazem::ler_task(projeto, id)?.etapa;
    if !(Etapa::Implementar..=Etapa::Qa).contains(&etapa) {
        return Err(regra!("Só dá para desfazer de Implementar ao QA; a task está em {}.", etapa.nome()));
    }
    let ponto = voltar_atras::trocar(projeto, id, refazer)?;
    let mut task = armazem::ler_task(projeto, id)?;
    let n = ponto.resumo().total;
    task.registrar(match (ponto.acao == voltar_atras::REINICIAR, refazer) {
        (true, true) => format!("O código de antes da implementação voltou de novo: {n} arquivo(s)."),
        (true, false) => format!("O código que o reinício tinha tirado voltou: {n} arquivo(s)."),
        (false, true) => format!("Última execução do Desenvolvedor refeita: {n} arquivo(s)."),
        (false, false) => format!("Última execução do Desenvolvedor desfeita: {n} arquivo(s) voltaram ao que eram."),
    });
    task.implementacao = if refazer { ponto.relato_depois } else { ponto.relato_antes };
    task.codigo_alterado_em = Some(agora());
    // Desfeita, ela não deixou nada de onde continuar.
    task.interrompida = None;
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

/// O projeto no ar para o QA, se houver um comando configurado. Cai no `Drop`.
fn subir_para_o_qa(codigo: &Path, config: &ConfigProjeto, vars: &[Variavel], deve_parar: &dyn Fn() -> bool, ao_progresso: &mut dyn FnMut(String)) -> Resultado<Option<rodando::ProjetoNoAr>> {
    if config.qa_rodando.comando.trim().is_empty() {
        return Ok(None);
    }
    rodando::subir(codigo, &config.qa_rodando, &pares(vars), deve_parar, &mut |l| ao_progresso(ambiente::mascarar(&l, vars))).map(Some)
}

/// Roda de novo os scripts do último QA, sem IA e sem custo: uma rodada nova, com
/// o que cada um mostrou. É o caminho depois de uma correção.
///
/// Com um `criterio`, roda só o dele, e o resultado entra na própria rodada: se o código
/// mudou depois dela, os outros continuam velhos, e o gate continua pedindo todos.
pub fn rodar_scripts_qa(projeto: &Path, id: &str, criterio: &str, ao_iniciar: impl Fn(u32), deve_parar: impl Fn() -> bool, mut ao_progresso: impl FnMut(String)) -> Resultado<VisaoTask> {
    let task = armazem::ler_task(projeto, id)?;
    if task.etapa != Etapa::Qa {
        return Err(regra!("Os scripts do QA rodam na etapa QA; a task está em {}.", task.etapa.nome()));
    }
    let anterior = task.qa.last().filter(|r| r.resultados.iter().any(|x| !x.script.is_empty())).ok_or_else(|| regra!("Nenhum critério do último QA tem script."))?;
    let so_este = anterior.resultados.iter().find(|x| x.id == criterio);
    if !criterio.is_empty() && so_este.is_none_or(|x| x.script.is_empty()) {
        return Err(regra!("{criterio} não tem script no último QA."));
    }
    let spec = spec::analisar(&armazem::ler_spec(projeto, id)?);
    let membros = multiprojeto::membros(projeto, &task);
    let config = multiprojeto::config_da_task(&membros);
    let vars = ambiente::carregar(projeto, id)?;
    let codigo_mudou = avaliar_gate(projeto, &task, &spec, &config)?.qa_velho;
    let antes = conferido::antes(&membros);
    copia::conferir(&task)?;

    let codigo = &membros[0].pasta;
    let no_ar = subir_para_o_qa(codigo, &config, &vars, &deve_parar, &mut ao_progresso)?;
    let playwright = Playwright::achar(projeto, &membros, &config.qa_rodando.url);
    let rodador = Rodador { projeto, codigo, playwright, task_id: id, vars: &vars, ao_iniciar: &ao_iniciar, deve_parar: &deve_parar };
    let resultados = match so_este {
        Some(r) => vec![rodador.repetir(r, anterior, &spec, &mut ao_progresso)],
        None => rodador.repetir_rodada(anterior, &spec, codigo_mudou, &mut ao_progresso),
    };
    drop(no_ar);
    // Sem IA não há gasto a registrar: parar no meio não deixa uma rodada pela metade.
    if deve_parar() {
        return Err(regra!("Você parou os scripts: o último QA continua como estava."));
    }

    let mut task = armazem::ler_task(projeto, id)?;
    if !criterio.is_empty() {
        let novo = resultados.into_iter().next();
        if let (Some(novo), Some(r)) = (novo, task.qa.last_mut().and_then(|q| q.resultados.iter_mut().find(|r| r.id == criterio))) {
            // A frase inteira em cada caso: assim a tela consegue traduzir.
            let frase = match novo.status {
                StatusCriterio::Passou => format!("Script de {criterio} de novo: passou."),
                StatusCriterio::Falhou => format!("Script de {criterio} de novo: falhou."),
                StatusCriterio::NaoTestado => format!("Script de {criterio} de novo: não conseguiu testar."),
            };
            let adiado = r.ajuste == AjusteCriterio::Adiado;
            *r = novo;
            if adiado {
                encerrar_pendencias(&mut task, criterio, "o critério foi testado de novo");
            }
            task.registrar(frase);
        }
        armazem::gravar_task(projeto, &task)?;
        return visao(projeto, task);
    }
    let rodada = task.qa.len() as u32 + 1;
    let passaram = resultados.iter().filter(|r| r.status == StatusCriterio::Passou).count();
    task.registrar(format!("Scripts do QA de novo, rodada {rodada}: {passaram} de {} critério(s) passaram.", resultados.len()));
    task.qa.push(RodadaQa { rodada, em: agora(), resultados });
    antes.guardar(&membros, &task, Conferencia::Qa);
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

/// O script pedido, com a task na etapa em que ele existe.
fn script_da_task<'a>(task: &'a mut Task, nome: &str) -> Resultado<&'a mut crate::modelo::ScriptDaTask> {
    if task.etapa != Etapa::Concluida {
        return Err(regra!("Os scripts da task ficam na etapa Concluída; a task está em {}.", task.etapa.nome()));
    }
    task.scripts.iter_mut().find(|s| s.nome == nome).ok_or_else(|| regra!("A task não tem o script {nome}."))
}

/// Roda um script pedido por você, com os argumentos do formulário. `simular`: só
/// mostra o que faria. Falhar não é erro daqui: o resultado fica no script.
// Oito parâmetros, como `executar`: os três últimos são os ganchos.
#[allow(clippy::too_many_arguments)]
pub fn rodar_script(
    projeto: &Path,
    id: &str,
    nome: &str,
    valores: &BTreeMap<String, String>,
    simular: bool,
    ao_iniciar: impl Fn(u32),
    deve_parar: impl Fn() -> bool,
    mut ao_progresso: impl FnMut(String),
) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    let script = script_da_task(&mut task, nome)?.clone();
    copia::conferir(&task)?;
    let codigo = copia::pasta_do_codigo(projeto, &task);
    let vars = ambiente::carregar(projeto, id)?;
    ao_progresso(if simular { format!("Simulando o script {}", script.arquivo) } else { format!("Rodando o script {}", script.arquivo) });
    let rodador = Rodador { projeto, codigo: &codigo, playwright: None, task_id: id, vars: &vars, ao_iniciar: &ao_iniciar, deve_parar: &deve_parar };
    let execucao = scripts_da_task::rodar(&rodador, &script, valores, simular)?;

    let mut task = armazem::ler_task(projeto, id)?;
    let arquivo = &script.arquivo;
    task.registrar(match (execucao.parada, execucao.ok, simular) {
        (true, ..) => format!("Você parou o script {arquivo} no meio."),
        (_, true, true) => format!("Script {arquivo} simulado."),
        (_, false, true) => format!("A simulação do script {arquivo} falhou."),
        (_, true, false) => format!("Script {arquivo} rodou e deu certo."),
        (_, false, false) => format!("Script {arquivo} rodou e falhou."),
    });
    script_da_task(&mut task, nome)?.ultima = Some(execucao);
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

/// Tira um script da task (e o arquivo dele). O que ele já fez continua feito.
pub fn apagar_script(projeto: &Path, id: &str, nome: &str) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    let arquivo = script_da_task(&mut task, nome)?.arquivo.clone();
    let caminho = armazem::pasta_task(projeto, id)?.join(scripts_da_task::PASTA).join(&arquivo);
    if caminho.is_file() {
        std::fs::remove_file(caminho)?;
    }
    task.scripts.retain(|s| s.nome != nome);
    task.registrar(format!("Script {arquivo} apagado."));
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

/// Exclui a task, sem volta: a pasta dela (spec, estado, dados, scripts do QA) e as
/// variáveis de ambiente que só ela tinha. O código e as decisões já gravadas ficam.
pub fn apagar_task(projeto: &Path, id: &str) -> Resultado<()> {
    if !armazem::ler_task(projeto, id)?.copias.is_empty() {
        return Err(regra!("A task tem uma cópia do código. Tire a cópia antes de excluir."));
    }
    let pasta = armazem::pasta_task(projeto, id)?;
    // Primeiro sai da lista, de uma vez: com um arquivo aberto em outro programa, o
    // Windows recusa aqui, e a task continua inteira (e não pela metade).
    let saindo = armazem::pasta_tasks(projeto).join(format!(".apagando-{id}"));
    if saindo.exists() {
        std::fs::remove_dir_all(&saindo)?; // sobra de uma exclusão interrompida
    }
    std::fs::rename(&pasta, &saindo).map_err(|e| regra!("Não consegui excluir a task: feche os arquivos dela que estiverem abertos e tente de novo ({e})."))?;
    armazem::mudou();
    let ambiente_dela = ambiente::arquivo(projeto, Some(id))?;
    if ambiente_dela.is_file() {
        std::fs::remove_file(ambiente_dela)?;
    }
    std::fs::remove_dir_all(&saindo)?;
    Ok(())
}

/// As regras de negócio mapeadas. Num workspace, as de cada projeto, dividindo o
/// limite entre eles.
fn regras_de_negocio(membros: &[Membro], maximo: usize) -> String {
    if !membros[0].so_memoria {
        return crate::analises::ler_relatorio(&membros[0].pasta).map(|r| r.regras_para_prompt(maximo)).unwrap_or_default();
    }
    let com_regras: Vec<(&Membro, _)> = membros.iter().filter_map(|m| Some((m, crate::analises::ler_relatorio(&m.pasta)?))).collect();
    let parte = (maximo / com_regras.len().max(1)).max(1);
    com_regras.iter().map(|(m, r)| format!("### {}\n{}", m.nome, r.regras_para_prompt(parte))).collect::<Vec<_>>().join("\n")
}

// ---------------------------------------------------------------------------
// O prompt de sistema de cada agente
// ---------------------------------------------------------------------------

/// Uma parte do prompt de sistema e o tamanho dela (para a tela mostrar o custo).
#[derive(Serialize, Clone, Debug)]
pub struct ParteDoPrompt {
    pub nome: String,
    pub tokens: usize,
}

/// O prompt de sistema montado, com o tamanho de cada parte.
#[derive(Serialize, Clone, Debug)]
pub struct PromptMontado {
    pub texto: String,
    pub tokens: usize,
    pub partes: Vec<ParteDoPrompt>,
    /// Conceitos atribuídos que não existem mais na biblioteca (ficam de fora).
    pub conceitos_faltando: Vec<String>,
}

/// Monta o prompt de sistema de um agente: Constituição do projeto, a dele,
/// regras comuns, skill e conceitos. Usado na execução e na prévia da tela.
pub fn montar_sistema(projeto: &Path, dir_app: &Path, papel: Papel, config: &ConfigProjeto) -> PromptMontado {
    let perfil = equipe::perfil(papel);
    let ajustes = equipe::config_de(papel, config);
    // Os anexos do projeto e os dos workspaces dele (estes, com o caminho inteiro:
    // ficam fora da pasta em que o agente roda).
    let mut lista = anexos::listar(projeto);
    for w in workspace::do_projeto(projeto) {
        lista.extend(anexos::listar(&w).into_iter().map(|a| Anexo { caminho: w.join(&a.caminho).display().to_string(), ..a }));
    }
    let constituicao = constituicao::texto_para_prompt(&ler_constituicao_do_projeto(projeto), &workspace::constituicoes_do_projeto(projeto), &anexos::bloco_para_prompt(&lista));
    let do_agente = equipe::texto_do_agente(perfil, &ajustes.artigos);
    let skill = armazem::ler_skill_personalizada(projeto, perfil.skill).unwrap_or_else(|| perfil.skill_padrao.to_string());
    let (conceitos, conceitos_faltando) = biblioteca::buscar(dir_app, &ajustes.conceitos);
    let conceitos = biblioteca::texto_para_prompt(&conceitos);

    let texto = prompts::sistema(&PartesDoSistema { constituicao: &constituicao, do_agente: &do_agente, skill: &skill, conceitos: &conceitos });
    let partes = [
        ("Constituição do projeto", constituicao.as_str()),
        ("Constituição do agente", do_agente.as_str()),
        ("Regras comuns", equipe::REGRAS),
        ("Skill", skill.as_str()),
        ("Conceitos", conceitos.as_str()),
    ]
    .into_iter()
    .filter(|(_, t)| !t.trim().is_empty())
    .map(|(nome, t)| ParteDoPrompt { nome: nome.into(), tokens: biblioteca::estimar_tokens(t) })
    .collect();
    PromptMontado { tokens: biblioteca::estimar_tokens(&texto), texto, partes, conceitos_faltando }
}

/// A prévia do prompt de sistema de um agente (tela Agente).
pub fn previa_prompt(projeto: &Path, dir_app: &Path, papel: Papel) -> PromptMontado {
    montar_sistema(projeto, dir_app, papel, &armazem::ler_config(projeto))
}

// ---------------------------------------------------------------------------
// Biblioteca de conceitos (pessoal: vale para todos os projetos)
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug)]
pub struct VisaoBiblioteca {
    pub conceitos: Vec<Conceito>,
    /// Os exemplos que ainda não estão na sua biblioteca.
    pub exemplos: Vec<Conceito>,
    /// O pacote inicial: que conceitos cada agente recebe.
    pub pacote: Vec<biblioteca::ItemDoPacote>,
}

pub fn listar_biblioteca(dir_app: &Path) -> VisaoBiblioteca {
    let conceitos = biblioteca::listar(dir_app);
    let exemplos = biblioteca::exemplos().into_iter().filter(|e| !conceitos.iter().any(|c| c.id == e.id)).collect();
    VisaoBiblioteca { conceitos, exemplos, pacote: biblioteca::pacote() }
}

pub fn salvar_conceito(dir_app: &Path, conceito: Conceito) -> Resultado<VisaoBiblioteca> {
    biblioteca::salvar(dir_app, conceito)?;
    Ok(listar_biblioteca(dir_app))
}

pub fn apagar_conceito(dir_app: &Path, id: &str) -> Resultado<VisaoBiblioteca> {
    biblioteca::apagar(dir_app, id)?;
    Ok(listar_biblioteca(dir_app))
}

pub fn adicionar_exemplo(dir_app: &Path, id: &str) -> Resultado<VisaoBiblioteca> {
    biblioteca::adicionar_exemplo(dir_app, id)?;
    Ok(listar_biblioteca(dir_app))
}

/// Põe o pacote inicial na biblioteca e, com um projeto, dá a cada agente dele os
/// conceitos sugeridos.
pub fn adicionar_pacote(dir_app: &Path, projeto: Option<&Path>) -> Resultado<VisaoBiblioteca> {
    // Sem a .memoria preparada, gravar aqui a criaria sem o .gitignore dela.
    if projeto.is_some_and(|p| !armazem::pasta_memoria(p).is_dir()) {
        return Err(regra!("Prepare o projeto antes de dar o pacote à equipe."));
    }
    biblioteca::adicionar_pacote(dir_app)?;
    if let Some(projeto) = projeto {
        let mut config = armazem::ler_config(projeto);
        biblioteca::dar_pacote_a_equipe(&mut config);
        armazem::gravar_config(projeto, &config)?;
    }
    Ok(listar_biblioteca(dir_app))
}

/// Os critérios da spec que não têm resultado nesta rodada.
pub(crate) fn faltam_no_qa<'a>(spec: &'a spec::Spec, rodada: &RodadaQa) -> Vec<&'a str> {
    spec.criterios.iter().map(|c| c.id.as_str()).filter(|id| !rodada.resultados.iter().any(|r| r.id == *id)).collect()
}

/// O que precisa existir antes de cada ação (falhar aqui não gasta token).
fn conferir_pre_condicoes(acao: Acao, task: &Task, spec: &spec::Spec) -> Resultado<()> {
    match acao {
        Acao::Qa if spec.criterios.is_empty() => Err(regra!("A spec não tem critérios de aceite para testar.")),
        Acao::CorrigirVerificacao if task.verificacao.as_ref().map(|v| v.ok).unwrap_or(true) => {
            Err(regra!("Não há verificação falhando para corrigir."))
        }
        Acao::CorrigirRevisao => {
            let aceitos = task.revisoes.last().map(|r| r.achados.iter().filter(|a| a.decisao == DecisaoAchado::Aceito).count()).unwrap_or(0);
            if aceitos == 0 {
                Err(regra!("Aceite ao menos um achado da revisão para corrigir."))
            } else {
                Ok(())
            }
        }
        // Um critério que ainda não entrou em nenhuma rodada também é para testar.
        Acao::RetestarQa if task.qa.last().is_some_and(|q| !faltam_no_qa(spec, q).is_empty()) => Ok(()),
        Acao::CorrigirQa | Acao::RetestarQa => {
            let falhas = task.qa.last().map(|r| r.resultados.iter().any(|x| x.precisa_correcao())).unwrap_or(false);
            if falhas {
                Ok(())
            } else {
                Err(regra!("Nenhum critério do último QA precisa de correção (os ajustados por você ficam de fora)."))
            }
        }
        _ => Ok(()),
    }
}

/// As variáveis como pares (nome, valor), o formato do `Command::envs`.
fn pares(vars: &[Variavel]) -> Vec<(String, String)> {
    vars.iter().map(|v| (v.nome.clone(), v.valor.clone())).collect()
}

/// O schema vai numa linha só na linha de comando.
fn minificar(schema: &str) -> Resultado<String> {
    Ok(serde_json::to_string(&serde_json::from_str::<serde_json::Value>(schema)?)?)
}

/// Roda o comando de teste do projeto, que o gate cobra do Implementar ao QA.
/// Com mais de um projeto, roda o comando de teste de cada um (multiprojeto.rs).
pub fn rodar_verificacao(projeto: &Path, id: &str, ao_iniciar: impl Fn(u32), deve_parar: impl Fn() -> bool) -> Resultado<VisaoTask> {
    let vars = ambiente::carregar(projeto, id)?;
    match verificar(projeto, id, &vars, &ao_iniciar, &deve_parar)? {
        Some(task) => visao(projeto, task),
        None => Err(regra!("Você parou a verificação: a anterior continua como estava.")),
    }
}

/// Roda os testes do projeto e grava o resultado, com o código que eles viram.
/// `None`: você parou no meio, e nada muda.
fn verificar(projeto: &Path, id: &str, vars: &[Variavel], ao_iniciar: &impl Fn(u32), deve_parar: &impl Fn() -> bool) -> Resultado<Option<Task>> {
    let task = armazem::ler_task(projeto, id)?;
    copia::conferir(&task)?;
    let membros = multiprojeto::membros(projeto, &task);
    let antes = conferido::antes(&membros);
    let mut resultado = multiprojeto::verificar_todos(&membros, &pares(vars), ao_iniciar, deve_parar)?;
    // Parar mata o comando, e ele sai com erro: sem conferir, pareceria um teste quebrado.
    if deve_parar() {
        return Ok(None);
    }
    resultado.saida = ambiente::mascarar(&resultado.saida, vars);
    let mut task = armazem::ler_task(projeto, id)?;
    task.registrar(format!("Verificação `{}`: {}.", resultado.comando, if resultado.ok { "passou" } else { "falhou" }));
    task.verificacao = Some(resultado);
    antes.guardar(&membros, &task, Conferencia::Verificacao);
    armazem::gravar_task(projeto, &task)?;
    Ok(Some(task))
}

/// Cria uma task a partir de uma task do Jira ou de uma issue do GitHub: o
/// título vem com a chave, e a descrição vai para o Contexto da spec.
pub fn criar_task_de_item(projeto: &Path, item: &crate::integracoes::ItemExterno) -> Resultado<VisaoTask> {
    if let Some(t) = armazem::listar_tasks(projeto).into_iter().find(|t| t.origem.as_ref().map(|o| o.chave == item.chave).unwrap_or(false)) {
        return Err(regra!("{} já virou a task {}.", item.chave, t.id));
    }
    let v = criar_task(projeto, &format!("{} · {}", item.chave, item.titulo))?;
    let id = v.task.id.clone();
    // A descrição entra no Contexto (cortada: specs longas custam token em toda execução).
    let descricao: String = item.descricao.chars().take(6000).collect();
    let contexto = format!("Origem: [{}]({}) · {} · {}\n\n{}", item.chave, item.url, item.tipo, item.estado, descricao.trim());
    let spec_md = spec::substituir_secao(&v.spec_md, "Contexto", &contexto);
    armazem::gravar_spec(projeto, &id, &spec_md)?;
    let mut task = armazem::ler_task(projeto, &id)?;
    task.origem = Some(crate::modelo::VinculoExterno { origem: item.origem, chave: item.chave.clone(), url: item.url.clone() });
    task.tags = tags::arrumar(projeto, &item.etiquetas);
    task.registrar(format!("Criada a partir de {} ({}).", item.chave, item.url));
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

/// Define os outros projetos da task (substitui a lista).
pub fn definir_projetos_da_task(projeto: &Path, id: &str, projetos: Vec<ProjetoDaTask>) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    let principal = projeto.canonicalize().unwrap_or_else(|_| projeto.to_path_buf());
    let mut limpos: Vec<ProjetoDaTask> = Vec::new();
    for p in projetos {
        let pasta = PathBuf::from(p.pasta.trim());
        if !pasta.is_dir() {
            return Err(regra!("A pasta não existe: {}", pasta.display()));
        }
        if pasta.canonicalize().unwrap_or_else(|_| pasta.clone()) == principal {
            return Err(regra!("Esse já é o projeto principal da task."));
        }
        if limpos.iter().any(|l| Path::new(&l.pasta) == pasta) {
            continue;
        }
        limpos.push(ProjetoDaTask { pasta: pasta.display().to_string(), papel: p.papel.trim().to_string() });
    }
    if limpos.is_empty() && workspace::eh_workspace(projeto) {
        return Err(regra!("Uma task de workspace precisa de ao menos um projeto."));
    }
    let nomes: Vec<String> = limpos.iter().map(|p| workspace::nome(Path::new(&p.pasta))).collect();
    task.registrar(if nomes.is_empty() { "A task voltou a ter um projeto só.".to_string() } else { format!("Projetos da task: {}.", nomes.join(", ")) });
    task.projetos = limpos;
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

// ---------------------------------------------------------------------------
// Propostas, achados e memória
// ---------------------------------------------------------------------------

/// Aplica a proposta de spec ou de plano no `spec.md`.
pub fn aplicar_proposta(projeto: &Path, id: &str) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    match task.proposta.take() {
        Some(Proposta::Spec { texto, .. }) => {
            // A proposta foi escrita antes de algumas respostas: elas não se perdem.
            armazem::gravar_spec(projeto, id, &com_respostas(&texto, &task))?;
            task.registrar("Spec proposta aplicada.");
        }
        Some(Proposta::Plano { texto }) => {
            let atual = armazem::ler_spec(projeto, id)?;
            armazem::gravar_spec(projeto, id, &spec::substituir_secao(&atual, "Plano", &texto))?;
            task.plano_aprovado = false;
            task.registrar("Plano proposto aplicado (aguarda sua aprovação).");
        }
        Some(p @ Proposta::Memoria { .. }) => {
            task.proposta = Some(p); // devolve: a memória é gravada por gravar_memoria
            return Err(regra!("Revise os itens e use \"Gravar na memória\"."));
        }
        None => return Err(regra!("Não há proposta para aplicar.")),
    }
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

pub fn descartar_proposta(projeto: &Path, id: &str) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    if task.proposta.take().is_some() {
        task.registrar("Proposta descartada.");
        armazem::gravar_task(projeto, &task)?;
    }
    visao(projeto, task)
}

/// Aceitar ou descartar um achado da última revisão. Descartar exige motivo.
pub fn decidir_achado(projeto: &Path, id: &str, achado_id: &str, decisao: DecisaoAchado, motivo: &str, tipo: TipoPendencia) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    let revisao = task.revisoes.last_mut().ok_or_else(|| regra!("Não há revisão."))?;
    let achado = revisao.achados.iter_mut().find(|a| a.id == achado_id).ok_or_else(|| regra!("Achado {achado_id} não está na última revisão."))?;
    if decisao == DecisaoAchado::Descartado && motivo.trim().is_empty() {
        return Err(regra!("Diga por que o achado {achado_id} não vale (fica registrado e o Revisor não repete)."));
    }
    if decisao == DecisaoAchado::Adiado && motivo.trim().is_empty() {
        return Err(regra!("Diga do que o achado {achado_id} depende."));
    }
    let antes = achado.decisao;
    achado.decisao = decisao;
    achado.motivo_descarte = if matches!(decisao, DecisaoAchado::Descartado | DecisaoAchado::Adiado) { motivo.trim().to_string() } else { String::new() };
    match decisao {
        DecisaoAchado::Descartado => task.registrar(format!("Achado {achado_id} descartado: {}", motivo.trim())),
        DecisaoAchado::Corrigido => task.registrar(format!("Achado {achado_id} corrigido à mão.")),
        DecisaoAchado::Adiado => {
            let p = task.nova_pendencia(tipo, motivo, achado_id);
            task.registrar(format!("Achado {achado_id} adiado como pendência {p}: {}", motivo.trim()));
        }
        _ => {}
    }
    if antes == DecisaoAchado::Adiado && decisao != DecisaoAchado::Adiado {
        encerrar_pendencias(&mut task, achado_id, "decisão desfeita");
    }
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

// ---------------------------------------------------------------------------
// Ajustes das rejeições, pendências e intervenções
// ---------------------------------------------------------------------------

/// Sua dica para a correção de um achado (`R1-03`) ou critério (`CA-02`):
/// vai junto para o Desenvolvedor.
pub fn orientar(projeto: &Path, id: &str, item_id: &str, texto: &str) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    let texto = texto.trim().to_string();
    if let Some(a) = task.revisoes.last_mut().and_then(|r| r.achados.iter_mut().find(|a| a.id == item_id)) {
        a.orientacao = texto;
    } else if let Some(r) = task.qa.last_mut().and_then(|q| q.resultados.iter_mut().find(|r| r.id == item_id)) {
        r.orientacao = texto;
    } else {
        return Err(regra!("{item_id} não está na última revisão nem no último QA."));
    }
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

/// O seu ajuste num critério que o QA não aprovou: conferido à mão (com a
/// evidência), adiado (vira pendência) ou desfazer.
pub fn ajustar_criterio(projeto: &Path, id: &str, criterio_id: &str, ajuste: AjusteCriterio, texto: &str, tipo: TipoPendencia) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    if ajuste != AjusteCriterio::Nenhum && texto.trim().is_empty() {
        return Err(regra!(
            "{}",
            if ajuste == AjusteCriterio::ConferidoAMao { "Diga como você conferiu (vai na tabela de evidências)." } else { "Diga do que o critério depende." }
        ));
    }
    let r = task.qa.last_mut().and_then(|q| q.resultados.iter_mut().find(|r| r.id == criterio_id)).ok_or_else(|| regra!("{criterio_id} não está no último QA."))?;
    let antes = r.ajuste;
    // A sua marca se desfaz inteira. Um adiamento, só ele: a marca de baixo continua.
    if ajuste == AjusteCriterio::Nenhum && antes == AjusteCriterio::ConferidoAMao {
        if let Some(original) = r.antes_da_marca.take() {
            *r = *original;
        }
    }
    r.ajuste = ajuste;
    r.nota_ajuste = texto.trim().to_string();
    let texto_hist = match ajuste {
        AjusteCriterio::ConferidoAMao => format!("{criterio_id} conferido à mão: {}", texto.trim()),
        AjusteCriterio::Adiado => {
            let p = task.nova_pendencia(tipo, texto, criterio_id);
            format!("{criterio_id} adiado como pendência {p}: {}", texto.trim())
        }
        AjusteCriterio::Nenhum => format!("Ajuste de {criterio_id} desfeito."),
    };
    // Desfez um adiamento: a pendência dele se encerra junto.
    if antes == AjusteCriterio::Adiado && ajuste != AjusteCriterio::Adiado {
        encerrar_pendencias(&mut task, criterio_id, "ajuste desfeito");
    }
    task.registrar(texto_hist);
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

/// O que acompanha uma marca sua na tabela do QA.
#[derive(Debug, Default)]
pub struct ProvaDaMarca {
    pub evidencia: String,
    pub ressalva: String,
    /// Os passos para alguém repetir o teste. `None`: ficam os que a linha já tinha.
    pub como_rodar: Option<String>,
}

/// A sua marca num critério, na tabela do QA: passou, passou com uma ressalva ou não
/// passou. Vale com o QA ou sem ele: a primeira marca abre uma rodada. "Nenhuma" devolve o
/// que a linha dizia antes.
///
/// A `evidencia` (como você conferiu, ou o que aconteceu) só é dispensada quando a linha
/// já tem uma: o teste já tinha passado, e você só acrescenta a ressalva.
pub fn marcar_criterio(projeto: &Path, id: &str, criterio_id: &str, marca: Marca, prova: &ProvaDaMarca) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    if task.etapa != Etapa::Qa {
        return Err(regra!("Os critérios são marcados na etapa QA; a task está em {}.", task.etapa.nome()));
    }
    let spec = spec::analisar(&armazem::ler_spec(projeto, id)?);
    let texto = spec.criterios.iter().find(|c| c.id == criterio_id).map(|c| c.texto.clone());
    let linha = task.qa.last().and_then(|q| q.resultados.iter().find(|r| r.id == criterio_id)).cloned();
    if texto.is_none() && linha.is_none() {
        return Err(regra!("O critério {criterio_id} não está na spec."));
    }

    let membros = multiprojeto::membros(projeto, &task);
    // Sem rodada, ou com o código diferente do que a última viu, a marca abre outra.
    let velha = task.qa.last().is_some() && avaliar_gate(projeto, &task, &spec, &armazem::ler_config(projeto))?.qa_velho;
    let abre = marca != Marca::Nenhuma && (task.qa.is_empty() || velha);

    // A linha sem a sua marca, e a nova a partir dela: uma marca não se soma à outra.
    let atual = linha.unwrap_or_else(|| ResultadoCriterio { id: criterio_id.into(), criterio: texto.unwrap_or_default(), ..Default::default() });
    let mut original = atual.antes_da_marca.clone().map(|o| *o).unwrap_or_else(|| ResultadoCriterio { ajuste: AjusteCriterio::Nenhum, nota_ajuste: String::new(), ..atual.clone() });
    if abre && velha {
        // A prova era de outro código.
        original = scripts_qa::sem_prova(&original, task.qa.len() as u32);
    }
    let ja_provou = original.status == StatusCriterio::Passou;
    let evidencia = match prova.evidencia.trim() {
        "" if marca != Marca::NaoPassou && atual.ajuste == AjusteCriterio::ConferidoAMao => atual.nota_ajuste.clone(),
        e => e.to_string(),
    };
    let ressalva = prova.ressalva.trim();
    if marca == Marca::Ressalva && ressalva.is_empty() {
        return Err(regra!("Diga qual é a ressalva."));
    }
    if matches!(marca, Marca::Passou | Marca::Ressalva) && !ja_provou && evidencia.is_empty() {
        return Err(regra!("Diga como você conferiu (vai na tabela de evidências)."));
    }
    if marca == Marca::NaoPassou && evidencia.is_empty() {
        return Err(regra!("Diga o que aconteceu (vai na tabela de evidências)."));
    }
    let mut nova = ResultadoCriterio { orientacao: atual.orientacao.clone(), antes_da_marca: Some(Box::new(original.clone())), ..original.clone() };
    match marca {
        Marca::Passou | Marca::Ressalva => {
            nova.ressalva = if marca == Marca::Ressalva { ressalva.to_string() } else { String::new() };
            if !ja_provou {
                nova.ajuste = AjusteCriterio::ConferidoAMao;
                nova.nota_ajuste = evidencia;
            }
        }
        Marca::NaoPassou => {
            nova.status = StatusCriterio::Falhou;
            nova.como = CONFERIDO_A_MAO.into();
            nova.evidencia = evidencia;
            nova.ressalva.clear();
            nova.observacao.clear();
            // Passava com o defeito: não serve de prova, e o QA escreve outro.
            if ja_provou {
                nova.script.clear();
            }
        }
        Marca::Nenhuma => nova = ResultadoCriterio { orientacao: atual.orientacao.clone(), ..original },
    }
    // Com script, quem diz como rodar é o comando dele.
    if marca != Marca::Nenhuma && nova.script.is_empty() {
        nova.como_rodar = prova.como_rodar.as_deref().unwrap_or(&atual.como_rodar).trim().to_string();
    }
    // Uma linha que só existia pela marca sai com ela.
    let vazia = marca == Marca::Nenhuma && nova.status == StatusCriterio::NaoTestado && nova.como.is_empty() && nova.evidencia.is_empty() && nova.observacao.is_empty();

    let conferencia = abre.then(|| conferido::antes(&membros));
    if abre {
        let resultados = task.qa.last().map(scripts_qa::depois_da_mudanca).unwrap_or_default();
        task.qa.push(RodadaQa { rodada: task.qa.len() as u32 + 1, em: agora(), resultados });
    }
    if let Some(q) = task.qa.last_mut() {
        q.resultados.retain(|r| r.id != criterio_id);
        if !vazia {
            q.resultados.push(nova);
        }
        q.resultados.sort_by_key(|r| spec.criterios.iter().position(|c| c.id == r.id).unwrap_or(usize::MAX));
    }
    if task.qa.last().is_some_and(|q| q.resultados.is_empty()) {
        task.qa.pop();
    }
    if atual.ajuste == AjusteCriterio::Adiado {
        encerrar_pendencias(&mut task, criterio_id, "você marcou o critério");
    }
    task.registrar(match marca {
        Marca::Passou => format!("Você marcou {criterio_id}: passou."),
        Marca::Ressalva => format!("Você marcou {criterio_id}: passou com ressalva. {ressalva}"),
        Marca::NaoPassou => format!("Você marcou {criterio_id}: não passou."),
        Marca::Nenhuma => format!("Marca de {criterio_id} desfeita."),
    });
    if let Some(c) = conferencia {
        c.guardar(&membros, &task, Conferencia::Qa);
    }
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

/// O QA do time testou a entrega e devolveu. O critério que ele derrubou volta a
/// reprovar, com o relato como evidência, e a task volta para o QA: dali em diante é o
/// caminho de sempre (corrigir, testar de novo, provar).
///
/// `criterio_id` vazio: a spec não previa o caso. Então `esperado` vira um critério novo,
/// senão a correção não teria como ser provada.
pub fn registrar_reject(projeto: &Path, id: &str, texto: &str, criterio_id: &str, esperado: &str) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    if task.etapa < Etapa::Qa {
        return Err(regra!("Um reject é de uma task que já chegou ao QA; esta está em {}.", task.etapa.nome()));
    }
    let texto = texto.trim();
    if texto.is_empty() {
        return Err(regra!("Diga o que o QA encontrou."));
    }
    let spec_md = armazem::ler_spec(projeto, id)?;
    let mut spec = spec::analisar(&spec_md);
    let criterio = if criterio_id.is_empty() {
        // Uma linha só: é assim que a spec guarda um critério.
        let esperado = esperado.split_whitespace().collect::<Vec<_>>().join(" ");
        if esperado.is_empty() {
            return Err(regra!("Diga o que deveria acontecer: vira um critério de aceite novo."));
        }
        let novo = spec.proximo_criterio();
        let com_ele = spec::acrescentar_na_secao(&spec_md, "Critérios de aceite", &[format!("- {novo}: {esperado}")]);
        armazem::gravar_spec(projeto, id, &com_ele)?;
        spec = spec::analisar(&com_ele);
        novo
    } else {
        criterio_id.to_string()
    };
    let criterio = spec.criterios.iter().find(|c| c.id == criterio).cloned().ok_or_else(|| regra!("O critério {criterio} não está na spec."))?;

    // O primeiro reject abre uma rodada: a última, com o critério reprovado. Os seguintes
    // entram nela. A data continua sendo a do teste, porque o código testado é aquele.
    let ultima = task.qa.last().map(|q| q.rodada).unwrap_or(0);
    if task.qa.is_empty() || !task.rodada_de_reject(ultima) {
        let (em, resultados) = match task.qa.last() {
            Some(q) => (q.em.clone(), q.resultados.iter().map(|r| saidas::copiar_da_rodada(r, q.rodada)).collect()),
            None => (agora(), Vec::new()),
        };
        task.qa.push(RodadaQa { rodada: task.qa.len() as u32 + 1, em, resultados });
    }
    let rodada = task.qa.last().map(|q| q.rodada).unwrap_or(1);
    let reject = Reject { id: format!("RJ{}", task.rejects.len() + 1), em: agora(), texto: texto.to_string(), criterio: criterio.id.clone(), rodada };
    task.registrar(format!("O QA rejeitou {} ({}): {texto}", criterio.id, reject.id));
    let relatos: Vec<String> = task.rejects_abertos(&criterio.id).into_iter().chain([&reject]).map(|r| format!("{}: {}", r.id, r.texto)).collect();
    task.rejects.push(reject);

    // O script de antes passava com o defeito: não serve de prova, e o QA escreve outro.
    let linha = ResultadoCriterio {
        id: criterio.id.clone(),
        criterio: criterio.texto,
        status: StatusCriterio::Falhou,
        como: REJEITADO.into(),
        evidencia: relatos.join("\n"),
        ..Default::default()
    };
    if let Some(q) = task.qa.last_mut() {
        q.resultados.retain(|r| r.id != criterio.id);
        q.resultados.push(linha);
        q.resultados.sort_by_key(|r| spec.criterios.iter().position(|c| c.id == r.id).unwrap_or(usize::MAX));
    }
    encerrar_pendencias(&mut task, &criterio.id, "o QA rejeitou o critério");
    if task.etapa == Etapa::Concluida {
        task.etapa = Etapa::Qa;
        task.proposta = None; // a da memória é da etapa Concluída
    }
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

/// Deixa uma checagem do gate (pela descrição) como pendência: ela deixa de
/// travar a etapa atual.
pub fn adiar_checagem(projeto: &Path, id: &str, descricao: &str, tipo: TipoPendencia, texto: &str) -> Resultado<VisaoTask> {
    if texto.trim().is_empty() {
        return Err(regra!("Diga do que \"{descricao}\" depende."));
    }
    let mut task = armazem::ler_task(projeto, id)?;
    let p = task.nova_pendencia(tipo, texto, &gates::referencia_checagem(descricao));
    task.registrar(format!("\"{descricao}\" virou a pendência {p}: {}", texto.trim()));
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

/// Uma pendência avulsa (não ligada a nenhum item): só fica registrada.
pub fn nova_pendencia(projeto: &Path, id: &str, tipo: TipoPendencia, texto: &str) -> Resultado<VisaoTask> {
    if texto.trim().is_empty() {
        return Err(regra!("Descreva a pendência."));
    }
    let mut task = armazem::ler_task(projeto, id)?;
    let p = task.nova_pendencia(tipo, texto, "");
    task.registrar(format!("Pendência {p}: {}", texto.trim()));
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

/// Resolve uma pendência. O item que ela segurava volta a valer: o achado
/// volta para decidir, o critério volta a precisar de correção (ou reteste) e
/// a checagem do gate volta a travar até passar.
pub fn resolver_pendencia(projeto: &Path, id: &str, pendencia_id: &str, resolucao: &str) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    let p = task.pendencias.iter_mut().find(|p| p.id == pendencia_id && p.aberta()).ok_or_else(|| regra!("A pendência {pendencia_id} não está aberta."))?;
    p.resolvida_em = Some(agora());
    p.resolucao = resolucao.trim().to_string();
    let refere = p.refere.clone();
    if let Some(a) = task.revisoes.last_mut().and_then(|r| r.achados.iter_mut().find(|a| a.id == refere && a.decisao == DecisaoAchado::Adiado)) {
        a.decisao = DecisaoAchado::Pendente;
    }
    if let Some(r) = task.qa.last_mut().and_then(|q| q.resultados.iter_mut().find(|r| r.id == refere && r.ajuste == AjusteCriterio::Adiado)) {
        r.ajuste = AjusteCriterio::Nenhum;
    }
    task.registrar(format!("Pendência {pendencia_id} resolvida{}", if resolucao.trim().is_empty() { ".".to_string() } else { format!(": {}", resolucao.trim()) }));
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

/// Encerra as pendências abertas que seguram `refere` (o item foi decidido de outro jeito).
fn encerrar_pendencias(task: &mut Task, refere: &str, motivo: &str) {
    for p in task.pendencias.iter_mut().filter(|p| p.aberta() && p.refere == refere) {
        p.resolvida_em = Some(agora());
        p.resolucao = motivo.to_string();
    }
}

/// Uma intervenção sua no meio da etapa (mudança de negócio ou de rumo).
/// Vira uma nota ativa (vai no prompt de todos, acima do plano) e, se
/// `na_spec`, também uma linha na seção "Mudanças durante a task" da spec.
pub fn intervir(projeto: &Path, id: &str, texto: &str, na_spec: bool) -> Resultado<VisaoTask> {
    let texto = texto.trim();
    if texto.is_empty() {
        return Err(regra!("Escreva a intervenção."));
    }
    let mut task = armazem::ler_task(projeto, id)?;
    let nota_id = format!("N{}", task.notas.len() + 1);
    if na_spec {
        let spec_md = armazem::ler_spec(projeto, id)?;
        let linha = format!("- {} ({}): {texto}", &agora()[..10], task.etapa.nome());
        let analisada = spec::analisar(&spec_md);
        let atual = analisada.texto_da_secao("mudanças durante a task");
        let novo = if atual.trim().is_empty() { linha } else { format!("{}\n{linha}", atual.trim_end()) };
        armazem::gravar_spec(projeto, id, &spec::substituir_secao(&spec_md, "Mudanças durante a task", &novo))?;
    }
    task.notas.push(Nota { id: nota_id.clone(), em: agora(), etapa: task.etapa, texto: texto.to_string(), na_spec, ativa: true });
    task.registrar(format!("Intervenção {nota_id}{}: {texto}", if na_spec { " (também na spec)" } else { "" }));
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

/// Suas respostas às perguntas dos agentes (várias de uma vez). Cada uma vai para
/// a spec (como `[x]` em "Perguntas em aberto") e para o prompt de todos.
/// Responder de novo troca a resposta.
pub fn responder_perguntas(projeto: &Path, id: &str, respostas: &[RespostaPergunta]) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    // Confere todas antes de mudar qualquer uma.
    for r in respostas {
        if !task.perguntas.iter().any(|p| p.id == r.id) {
            return Err(regra!("A pergunta {} não existe nesta task.", r.id));
        }
        if !r.delegar && r.resposta.trim().is_empty() {
            return Err(regra!("Escreva a resposta de {} ou deixe o agente decidir.", r.id));
        }
    }
    for r in respostas {
        if let Some(p) = task.perguntas.iter_mut().find(|p| p.id == r.id) {
            p.situacao = if r.delegar { SituacaoPergunta::Delegada } else { SituacaoPergunta::Respondida };
            p.resposta = if r.delegar { String::new() } else { r.resposta.trim().to_string() };
            p.respondida_em = Some(agora());
        }
        task.registrar(if r.delegar { format!("{}: você deixou o agente decidir.", r.id) } else { format!("{} respondida: {}", r.id, r.resposta.trim()) });
    }
    let spec_md = armazem::ler_spec(projeto, id)?;
    let nova = com_respostas(&spec_md, &task);
    if nova != spec_md {
        armazem::gravar_spec(projeto, id, &nova)?;
    }
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

/// A spec com todas as perguntas já respondidas anotadas em "Perguntas em aberto".
fn com_respostas(spec_md: &str, task: &Task) -> String {
    task.perguntas
        .iter()
        .filter(|p| !p.aberta())
        .fold(spec_md.to_string(), |md, p| spec::anotar_resposta(&md, &p.texto, p.resposta_escrita()))
}

/// Tira uma intervenção dos próximos prompts (ela fica no histórico).
pub fn desativar_nota(projeto: &Path, id: &str, nota_id: &str) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    let n = task.notas.iter_mut().find(|n| n.id == nota_id).ok_or_else(|| regra!("A intervenção {nota_id} não existe."))?;
    n.ativa = false;
    task.registrar(format!("Intervenção {nota_id} desativada."));
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

/// Grava decisões e aprendizados. Só na etapa Concluída: a memória do projeto
/// cresce no fim da task, quando você pede, e não durante o trabalho.
pub fn gravar_memoria(projeto: &Path, id: &str, itens: &[ItemMemoria]) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    if task.etapa != Etapa::Concluida {
        return Err(regra!("A memória só é gravada no fim da task (etapa Concluída)."));
    }
    let alterados = gravar_nos_destinos(projeto, &task, itens)?;
    if matches!(task.proposta, Some(Proposta::Memoria { .. })) {
        task.proposta = None;
    }
    task.registrar(format!("Memória: {} item(ns) gravado(s) em {}.", itens.len(), alterados.join(" e ")));
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

/// Um lugar onde a memória desta task pode ser gravada.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct DestinoMemoria {
    pub pasta: String,
    pub nome: String,
    /// É um workspace (vale para todos os projetos dele)?
    pub workspace: bool,
}

/// Além de onde a task mora: os workspaces do projeto ou, numa task de workspace,
/// os projetos dela que já têm `.memoria`.
fn destinos_da_memoria(projeto: &Path, task: &Task) -> Vec<DestinoMemoria> {
    let destino = |p: &Path, workspace| DestinoMemoria { pasta: p.display().to_string(), nome: workspace::nome(p), workspace };
    if workspace::eh_workspace(projeto) {
        return task.projetos.iter().map(|p| PathBuf::from(&p.pasta)).filter(|p| armazem::pasta_memoria(p).is_dir()).map(|p| destino(&p, false)).collect();
    }
    workspace::do_projeto(projeto).iter().map(|w| destino(w, true)).collect()
}

/// Grava cada item no destino dele. Confere todos antes de gravar o primeiro.
fn gravar_nos_destinos(projeto: &Path, task: &Task, itens: &[ItemMemoria]) -> Resultado<Vec<String>> {
    let destinos = destinos_da_memoria(projeto, task);
    if let Some(i) = itens.iter().find(|i| !i.destino.is_empty() && !destinos.iter().any(|d| d.pasta == i.destino)) {
        return Err(regra!("Não dá para gravar a memória desta task em {}.", i.destino));
    }
    let daqui: Vec<ItemMemoria> = itens.iter().filter(|i| i.destino.is_empty()).cloned().collect();
    let mut alterados = if daqui.is_empty() && !itens.is_empty() { Vec::new() } else { memoria::gravar(projeto, &task.id, &agora(), &daqui)? };
    for d in &destinos {
        let deste: Vec<ItemMemoria> = itens.iter().filter(|i| i.destino == d.pasta).cloned().collect();
        if deste.is_empty() {
            continue;
        }
        // Lido de fora, "003-db" não diz de onde é.
        let origem = format!("{} ({})", task.id, workspace::nome(projeto));
        alterados.extend(memoria::gravar(Path::new(&d.pasta), &origem, &agora(), &deste)?.into_iter().map(|a| format!("{}/{a}", d.nome)));
    }
    Ok(alterados)
}

/// A tabela de evidências do último QA, em Markdown (para colar no PR).
pub fn tabela_evidencias(projeto: &Path, id: &str) -> Resultado<String> {
    let task = armazem::ler_task(projeto, id)?;
    let rodada = task.qa.last().ok_or_else(|| regra!("O QA ainda não rodou."))?;
    Ok(tabela_markdown(&task, rodada))
}

fn tabela_markdown(task: &Task, rodada: &RodadaQa) -> String {
    // Célula de tabela Markdown não pode ter `|` nem quebra de linha.
    let celula = |s: &str| s.replace('|', "\\|").replace('\n', " ");
    let mut t = format!("### Evidências dos testes · {} (QA rodada {}, {})\n\n", task.titulo, rodada.rodada, rodada.em.get(..16).unwrap_or(&rodada.em).replace('T', " "));
    t.push_str("| Critério | Status | Como foi testado | Evidência |\n|---|---|---|---|\n");
    for r in &rodada.resultados {
        let status = match (r.ajuste, r.status) {
            // O seu ajuste aparece como tal: honesto com quem lê o PR.
            (AjusteCriterio::ConferidoAMao, _) if !r.ressalva.is_empty() => "⚠️ Conferido à mão, com ressalva",
            (AjusteCriterio::ConferidoAMao, _) => "✅ Conferido à mão",
            (AjusteCriterio::Adiado, _) => "⏸ Pendente (depende de fora)",
            (_, StatusCriterio::Passou) if !r.ressalva.is_empty() => "⚠️ Passou com ressalva",
            (_, StatusCriterio::Passou) => "✅ Passou",
            (_, StatusCriterio::Falhou) => "❌ Não passou",
            (_, StatusCriterio::NaoTestado) => "⚪ Não testado",
        };
        let mut evidencia = match r.ajuste {
            AjusteCriterio::Nenhum => r.evidencia.clone(),
            _ if r.evidencia.is_empty() => r.nota_ajuste.clone(),
            _ => format!("{} (QA: {})", r.nota_ajuste, r.evidencia),
        };
        if !r.ressalva.is_empty() {
            evidencia.push_str(&format!(" **Ressalva:** {}", r.ressalva));
        }
        let mut como = if r.como.is_empty() { String::new() } else { format!("`{}`", celula(&r.como)) };
        if !r.script.is_empty() && r.status != StatusCriterio::NaoTestado {
            como.push_str(&format!(" (script `{}`, 2 execuções iguais)", r.script));
        }
        if !r.como_rodar.is_empty() {
            como.push_str(&format!(" **Para repetir:** {}", celula(&r.como_rodar)));
        }
        t.push_str(&format!("| **{}** {} | {status} | {} | {} |\n", r.id, celula(&r.criterio), como.trim(), celula(&evidencia)));
    }
    let abertas: Vec<&crate::modelo::Pendencia> = task.pendencias.iter().filter(|p| p.aberta()).collect();
    if !abertas.is_empty() {
        t.push_str("\n**Pendências** (não travaram a entrega; dependem de fora):\n\n");
        for p in abertas {
            let tipo = if p.tipo == TipoPendencia::Negocio { "decisão de negócio" } else { "dependência externa" };
            t.push_str(&format!("- {} ({tipo}): {}\n", p.id, celula(&p.texto)));
        }
    }
    if !task.rejects.is_empty() {
        t.push_str("\n**Rejects do QA** (cada um é um caso de teste do critério dele, na tabela acima):\n\n");
        for r in &task.rejects {
            t.push_str(&format!("- {} ({}): {}\n", r.id, r.criterio, celula(&r.texto)));
        }
    }
    t
}

// ---------------------------------------------------------------------------
// Constituição
// ---------------------------------------------------------------------------

/// Um artigo fixo, para a tela.
#[derive(Serialize, Clone, Debug)]
pub struct ArtigoFixo {
    pub id: String,
    pub texto: String,
    /// O app garante (bloqueio ou gate), além de pedir no prompt.
    pub garantido: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct VisaoConstituicao {
    /// O `constituicao.md` (ou o modelo, se ainda não existe).
    pub texto: String,
    pub existe: bool,
    pub fixos: Vec<ArtigoFixo>,
    pub artigos: Vec<String>,
    pub protegidos: Vec<String>,
    pub anexos: Vec<Anexo>,
    /// O que vem dos workspaces do projeto e também vale aqui (só leitura).
    pub herdados: Vec<ConstituicaoHerdada>,
    /// Os erros que se repetiram em várias tasks e ainda não viraram regra.
    pub erros_repetidos: Vec<ErroRepetido>,
}

#[derive(Serialize, Clone, Debug)]
pub struct ConstituicaoHerdada {
    pub workspace: String,
    pub artigos: Vec<String>,
    pub protegidos: Vec<String>,
}

pub fn ler_constituicao(projeto: &Path) -> VisaoConstituicao {
    let caminho = armazem::arquivo_constituicao(projeto);
    let existe = caminho.exists();
    let texto = if existe { armazem::ler_ou_vazio(&caminho) } else { MODELO_CONSTITUICAO.to_string() };
    let c = constituicao::analisar(&texto);
    VisaoConstituicao {
        herdados: workspace::constituicoes_do_projeto(projeto)
            .into_iter()
            .map(|(workspace, c)| ConstituicaoHerdada { workspace, artigos: c.artigos, protegidos: c.protegidos })
            .collect(),
        fixos: constituicao::ARTIGOS_FIXOS
            .iter()
            .map(|(id, texto, garantido)| ArtigoFixo { id: id.to_string(), texto: texto.to_string(), garantido: *garantido })
            .collect(),
        artigos: c.artigos,
        protegidos: c.protegidos,
        anexos: anexos::listar(projeto),
        erros_repetidos: erros_repetidos::repetidos(projeto),
        texto,
        existe,
    }
}

pub fn salvar_constituicao(projeto: &Path, texto: &str) -> Resultado<VisaoConstituicao> {
    if !armazem::pasta_memoria(projeto).is_dir() {
        return Err(regra!("Prepare o projeto antes."));
    }
    armazem::gravar(&armazem::arquivo_constituicao(projeto), texto)?;
    Ok(ler_constituicao(projeto))
}

/// O que fazer com um erro que se repete: com `artigo`, ele entra na Constituição;
/// vazio, não é uma regra. Nos dois casos, não é sugerido de novo.
pub fn decidir_erro_repetido(projeto: &Path, tipo: &str, artigo: &str) -> Resultado<VisaoConstituicao> {
    if !armazem::pasta_memoria(projeto).is_dir() {
        return Err(regra!("Prepare o projeto antes."));
    }
    let artigo = artigo.split_whitespace().collect::<Vec<_>>().join(" ");
    let atual = ler_constituicao(projeto);
    if !artigo.is_empty() && !atual.artigos.contains(&artigo) {
        salvar_constituicao(projeto, &spec::acrescentar_na_secao(&atual.texto, "Artigos", &[format!("- {artigo}")]))?;
    }
    erros_repetidos::decidir(projeto, tipo)?;
    Ok(ler_constituicao(projeto))
}

/// Anexa um arquivo à Constituição (`conteudo` em base64). Mesmo nome = substitui.
pub fn anexar_na_constituicao(projeto: &Path, nome: &str, conteudo: &str) -> Resultado<VisaoConstituicao> {
    if !armazem::pasta_memoria(projeto).is_dir() {
        return Err(regra!("Prepare o projeto antes."));
    }
    anexos::anexar(projeto, nome, conteudo)?;
    Ok(ler_constituicao(projeto))
}

pub fn descrever_anexo(projeto: &Path, nome: &str, descricao: &str) -> Resultado<VisaoConstituicao> {
    anexos::descrever(projeto, nome, descricao)?;
    Ok(ler_constituicao(projeto))
}

pub fn remover_anexo(projeto: &Path, nome: &str) -> Resultado<VisaoConstituicao> {
    anexos::remover(projeto, nome)?;
    Ok(ler_constituicao(projeto))
}

// ---------------------------------------------------------------------------
// Ambiente e dados de teste
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug)]
pub struct VisaoAmbiente {
    /// O conteúdo do `.env` (comum ou da task).
    pub texto: String,
    pub variaveis: Vec<Variavel>,
    /// Linhas com problema no `.env`.
    pub erros: Vec<String>,
    /// Na visão da task: os nomes que vêm do comum e não foram sobrescritos.
    pub herdadas: Vec<String>,
    pub dados: Vec<ArquivoDado>,
}

/// `task_id = None` → o `comum.env` e os dados do projeto.
pub fn ler_ambiente(projeto: &Path, task_id: Option<&str>) -> Resultado<VisaoAmbiente> {
    let texto = ambiente::ler_texto(projeto, task_id)?;
    let (variaveis, erros) = ambiente::analisar(&texto);
    let herdadas = match task_id {
        None => Vec::new(),
        Some(_) => {
            let (comum, _) = ambiente::analisar(&ambiente::ler_texto(projeto, None)?);
            comum.into_iter().filter(|c| !variaveis.iter().any(|v| v.nome == c.nome)).map(|c| c.nome).collect()
        }
    };
    Ok(VisaoAmbiente { texto, variaveis, erros, herdadas, dados: ambiente::listar_dados(projeto, task_id)? })
}

pub fn salvar_ambiente(projeto: &Path, task_id: Option<&str>, texto: &str) -> Resultado<VisaoAmbiente> {
    if !armazem::pasta_memoria(projeto).is_dir() {
        return Err(regra!("Prepare o projeto antes."));
    }
    ambiente::gravar(projeto, task_id, texto)?;
    ler_ambiente(projeto, task_id)
}

/// Cria (se faltar) e devolve a pasta de dados de teste, para abrir no Explorer.
pub fn pasta_dados(projeto: &Path, task_id: Option<&str>) -> Resultado<PathBuf> {
    let pasta = ambiente::pasta_dados(projeto, task_id)?;
    std::fs::create_dir_all(&pasta)?;
    Ok(pasta)
}

// ---------------------------------------------------------------------------
// Equipe e configuração
// ---------------------------------------------------------------------------

pub fn listar_equipe(projeto: &Path) -> Vec<VisaoAgente> {
    let config = armazem::ler_config(projeto);
    equipe::EQUIPE
        .iter()
        .map(|p| VisaoAgente {
            papel: p.papel,
            nome: p.nome.into(),
            descricao: p.descricao.into(),
            ferramentas: p.ferramentas.iter().map(|s| s.to_string()).collect(),
            edita_codigo: p.edita_codigo,
            config: equipe::config_de(p.papel, &config),
            skill_personalizada: armazem::ler_skill_personalizada(projeto, p.skill).is_some(),
            arquivo_skill: format!(".memoria/skills/{}.md", p.skill),
        })
        .collect()
}

/// Copia a skill padrão para `.memoria/skills/` (se ainda não houver) e devolve o caminho.
pub fn personalizar_skill(projeto: &Path, papel: Papel) -> Resultado<PathBuf> {
    let perfil = equipe::perfil(papel);
    let caminho = armazem::arquivo_skill(projeto, perfil.skill);
    if !caminho.exists() {
        armazem::gravar(&caminho, perfil.skill_padrao)?;
    }
    Ok(caminho)
}

/// Apaga a skill personalizada: o agente volta a usar a padrão.
pub fn restaurar_skill(projeto: &Path, papel: Papel) -> Resultado<()> {
    let caminho = armazem::arquivo_skill(projeto, equipe::perfil(papel).skill);
    if caminho.exists() {
        std::fs::remove_file(caminho)?;
    }
    Ok(())
}

pub fn salvar_config(projeto: &Path, config: ConfigProjeto) -> Resultado<ConfigProjeto> {
    if !(0.0..=10.0).contains(&config.nota_minima) {
        return Err(regra!("A nota mínima vai de 0 a 10."));
    }
    if config.limite_diff < 2_000 {
        return Err(regra!("O limite do diff precisa ser de pelo menos 2000 caracteres."));
    }
    if !config.teto_usd.is_finite() || config.teto_usd < 0.0 {
        return Err(regra!("O teto de gasto não pode ser negativo (0 = sem teto)."));
    }
    if config.tentativas > tentativas::MAXIMO {
        return Err(regra!("O app tenta de novo no máximo {} vezes.", tentativas::MAXIMO));
    }
    armazem::gravar_config(projeto, &config)?;
    Ok(config)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn prova(evidencia: &str, ressalva: &str) -> ProvaDaMarca {
        ProvaDaMarca { evidencia: evidencia.into(), ressalva: ressalva.into(), como_rodar: None }
    }

    /// Um projeto preparado numa pasta temporária, apagado no fim (Drop).
    struct ProjetoTeste(PathBuf);
    impl ProjetoTeste {
        fn novo(nome: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("tfl-fluxo-{nome}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            crate::projeto::preparar(&dir, false).unwrap();
            ProjetoTeste(dir)
        }
    }
    impl Drop for ProjetoTeste {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn task_pequena_vai_de_especificar_direto_para_implementar() {
        let p = ProjetoTeste::novo("pequena");
        let id = criar_task(&p.0, "Trocar um texto").unwrap().task.id;
        // Spec em branco: o modelo acompanha o tamanho, na ida e na volta.
        assert!(!definir_pequena(&p.0, &id, true).unwrap().spec_md.contains("## Plano"));
        assert!(definir_pequena(&p.0, &id, false).unwrap().spec_md.contains("## Plano"));
        // Com texto seu, a spec não muda.
        let texto = "# Trocar um texto\n\n## Objetivo\nO botão diz Salvar.\n\n## Critérios de aceite\n- CA-01: Dado o formulário, quando abre, então o botão mostra Salvar\n";
        salvar_spec(&p.0, &id, texto).unwrap();
        assert_eq!(definir_pequena(&p.0, &id, true).unwrap().spec_md, texto);

        let v = avancar(&p.0, &id, "").unwrap();
        assert_eq!(v.task.etapa, Etapa::Implementar);
        assert!(definir_pequena(&p.0, &id, false).is_err(), "o tamanho só muda em Especificar");
        assert!(voltar_para(&p.0, &id, Etapa::Planejar).is_err());
        assert_eq!(voltar(&p.0, &id).unwrap().task.etapa, Etapa::Especificar);
        definir_pequena(&p.0, &id, false).unwrap();
        assert_eq!(avancar(&p.0, &id, "").unwrap().task.etapa, Etapa::Planejar);
    }

    #[test]
    fn tags_sao_categorias_uma_grafia_so_por_projeto() {
        let p = ProjetoTeste::novo("tags");
        let texto = |lista: &[&str]| lista.iter().map(|t| t.to_string()).collect::<Vec<_>>();
        let a = criar_task(&p.0, "Tela").unwrap().task.id;
        let b = criar_task(&p.0, "Relatório").unwrap().task.id;
        assert_eq!(definir_tags(&p.0, &a, &texto(&["#Front-end", "  dívida   técnica ", "", "#"])).unwrap().task.tags, ["Front-end", "dívida técnica"]);
        // De outro jeito, é a mesma categoria: vale a grafia que o projeto já usa.
        assert_eq!(definir_tags(&p.0, &b, &texto(&["front-END", "Divida Tecnica", "front-end"])).unwrap().task.tags, ["Front-end", "dívida técnica"]);
        assert_eq!(crate::projeto::resumo(&p.0).tasks[0].tags, ["Front-end", "dívida técnica"]);

        // A task que vem do Jira ou do GitHub traz as etiquetas dela.
        let item = crate::integracoes::ItemExterno {
            origem: crate::modelo::OrigemExterna::Github, chave: "#42".into(), titulo: "Bug".into(), estado: "open".into(), tipo: "issue".into(), responsavel: String::new(),
            etiquetas: texto(&["bug", "front-end"]), atualizado_em: String::new(), url: "u".into(), descricao: String::new(),
        };
        assert_eq!(criar_task_de_item(&p.0, &item).unwrap().task.tags, ["bug", "Front-end"]);

        // Tirar é mandar a lista sem ela.
        assert!(definir_tags(&p.0, &a, &[]).unwrap().task.tags.is_empty());
    }

    #[test]
    fn erro_repetido_vira_artigo_no_fim_da_secao_e_nao_volta() {
        let p = ProjetoTeste::novo("repetido");
        std::fs::remove_file(armazem::arquivo_constituicao(&p.0)).unwrap(); // vale também sem o arquivo
        for n in 1..=3 {
            let id = criar_task(&p.0, &format!("T{n}")).unwrap().task.id;
            let mut task = armazem::ler_task(&p.0, &id).unwrap();
            task.etapa = Etapa::Revisar;
            let resposta = serde_json::json!({"nota": 8, "resumo": "", "achados": [{"severidade": "importante", "arquivo": "a.ts", "linha": 0, "problema": "p", "cenario": "c", "sugestao": "s", "regra": "", "tipo": "Erro engolido", "licao": "Todo erro é tratado."}]});
            saidas::aplicar(Acao::Revisar, &resposta, &mut task, &spec::Spec::default()).unwrap();
            armazem::gravar_task(&p.0, &task).unwrap();
        }
        let v = abrir_task(&p.0, "003-t3").unwrap();
        assert_eq!((v.erros_repetidos.len(), v.erros_repetidos[0].tipo.as_str()), (1, "erro-engolido"));

        let c = decidir_erro_repetido(&p.0, "erro-engolido", " Todo erro é tratado\n ou registrado. ").unwrap();
        assert_eq!(c.artigos, ["Todo erro é tratado ou registrado."]);
        assert!(c.texto.find("Todo erro é").unwrap() < c.texto.find("## Arquivos protegidos").unwrap());
        assert!(c.erros_repetidos.is_empty() && abrir_task(&p.0, "003-t3").unwrap().erros_repetidos.is_empty());
    }

    #[test]
    fn task_nova_nasce_na_especificacao_com_o_modelo() {
        let p = ProjetoTeste::novo("criar");
        let v = criar_task(&p.0, "Login com Google").unwrap();
        assert_eq!(v.task.id, "001-login-com-google");
        assert_eq!(v.task.etapa, Etapa::Especificar);
        assert!(v.spec_md.starts_with("# Login com Google"));
        assert!(!v.gate.passou, "o modelo vazio não passa no gate");
    }

    #[test]
    fn avancar_sem_gate_exige_motivo_e_registra() {
        let p = ProjetoTeste::novo("avancar");
        let id = criar_task(&p.0, "X").unwrap().task.id;
        assert!(avancar(&p.0, &id, "").is_err());
        let v = avancar(&p.0, &id, "spike, sem critério ainda").unwrap();
        assert_eq!(v.task.etapa, Etapa::Planejar);
        assert!(v.task.historico.last().unwrap().texto.contains("SEM passar no gate"));
    }

    #[test]
    fn ver_uma_etapa_passada_nao_muda_a_task_e_voltar_para_pula_direto() {
        let p = ProjetoTeste::novo("navegar");
        let id = criar_task(&p.0, "X").unwrap().task.id;
        for _ in 0..3 {
            avancar(&p.0, &id, "teste").unwrap();
        }
        assert_eq!(armazem::ler_task(&p.0, &id).unwrap().etapa, Etapa::Revisar);

        // Ver Planejar: a visão vem com a etapa e o gate de lá; o disco não muda.
        let vista = ver_etapa(&p.0, &id, Etapa::Planejar).unwrap();
        assert_eq!(vista.task.etapa, Etapa::Planejar);
        assert!(vista.gate.checagens.iter().any(|c| c.descricao.contains("plano") || c.descricao.contains("Plano")), "gate do Planejar");
        assert_eq!(armazem::ler_task(&p.0, &id).unwrap().etapa, Etapa::Revisar);
        assert!(ver_etapa(&p.0, &id, Etapa::Qa).is_err(), "etapa futura não se vê");

        // Voltar direto para Especificar: uma linha só no histórico.
        let antes = armazem::ler_task(&p.0, &id).unwrap().historico.len();
        let v = voltar_para(&p.0, &id, Etapa::Especificar).unwrap();
        assert_eq!(v.task.etapa, Etapa::Especificar);
        assert_eq!(v.task.historico.len(), antes + 1);
        assert!(v.task.historico.last().unwrap().texto.contains("Revisar para Especificar"));
        assert!(voltar_para(&p.0, &id, Etapa::Qa).is_err(), "não avança por aqui");
    }

    #[test]
    fn mudar_o_plano_retira_a_aprovacao() {
        let p = ProjetoTeste::novo("plano");
        let id = criar_task(&p.0, "X").unwrap().task.id;
        aprovar_plano(&p.0, &id, true).unwrap();
        let spec = armazem::ler_spec(&p.0, &id).unwrap();
        let v = salvar_spec(&p.0, &id, &spec::substituir_secao(&spec, "Plano", "novo")).unwrap();
        assert!(!v.task.plano_aprovado);
    }

    #[test]
    fn memoria_so_na_etapa_concluida() {
        let p = ProjetoTeste::novo("memoria");
        let id = criar_task(&p.0, "X").unwrap().task.id;
        let item = ItemMemoria { tipo: crate::modelo::TipoMemoria::Decisao, titulo: "T".into(), texto: "x".into(), motivo: String::new(), destino: String::new() };
        assert!(gravar_memoria(&p.0, &id, std::slice::from_ref(&item)).is_err());
        let mut t = armazem::ler_task(&p.0, &id).unwrap();
        t.etapa = Etapa::Concluida;
        armazem::gravar_task(&p.0, &t).unwrap();
        gravar_memoria(&p.0, &id, &[item]).unwrap();
        assert!(armazem::ler_ou_vazio(&armazem::arquivo_decisoes(&p.0)).contains("· T"));
    }

    /// Teste de ponta a ponta com o Claude de verdade (gasta alguns centavos).
    /// Não roda no `cargo test` normal; rode com:
    /// `cargo test -- --ignored --nocapture especificador_de_verdade`
    #[test]
    #[ignore]
    fn especificador_de_verdade() {
        let p = ProjetoTeste::novo("claude");
        let mut config = armazem::ler_config(&p.0);
        config.equipe.insert(Papel::Especificador, crate::modelo::ConfigAgente { modelo: "haiku".into(), ..Default::default() });
        armazem::gravar_config(&p.0, &config).unwrap();
        let id = criar_task(&p.0, "Somar dois números").unwrap().task.id;
        salvar_spec(&p.0, &id, "# Somar dois números\n\n## Objetivo\nUma função soma(a, b) que devolve a soma.\n\n## Critérios de aceite\n- CA-01: soma rápida\n").unwrap();

        let mut linhas = Vec::new();
        let v = executar(&p.0, &p.0, &id, Acao::Especificar, "", |_| {}, || false, |l| linhas.push(l)).expect("o Especificador deveria responder");
        println!("progresso: {linhas:#?}");
        println!("custo: US$ {:.4}, tokens: {}", v.custo_usd, v.tokens);
        match v.task.proposta {
            Some(Proposta::Spec { texto, mudancas }) => {
                println!("mudanças: {mudancas:#?}\n---\n{texto}");
                assert!(texto.contains("CA-01"));
            }
            outra => panic!("esperava proposta de spec, veio {outra:?}"),
        }
    }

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
    fn constituicao_nasce_do_modelo_e_salva() {
        let p = ProjetoTeste::novo("constituicao");
        let c = ler_constituicao(&p.0);
        assert!(c.existe, "o preparar já cria");
        assert_eq!(c.fixos.len(), constituicao::ARTIGOS_FIXOS.len());
        let c = salvar_constituicao(&p.0, "## Artigos\n- Regra.\n## Arquivos protegidos\n- *.lock\n").unwrap();
        assert_eq!(c.artigos, vec!["Regra."]);
        assert_eq!(c.protegidos, vec!["*.lock"]);
    }

    #[test]
    fn anexo_da_constituicao_chega_ao_prompt_de_todo_agente() {
        let p = ProjetoTeste::novo("anexos");
        anexar_na_constituicao(&p.0, "api.md", "Q09OVEVVRE8=").unwrap(); // "CONTEUDO"
        let c = descrever_anexo(&p.0, "api.md", "ao mexer em endpoints").unwrap();
        assert_eq!(c.anexos.len(), 1);
        for perfil in equipe::EQUIPE {
            let texto = previa_prompt(&p.0, &p.0, perfil.papel).texto;
            assert!(texto.contains("`.memoria/anexos/api.md`: ao mexer em endpoints"), "{}", perfil.nome);
            assert!(!texto.contains("CONTEUDO"), "o conteúdo não gasta token em toda execução");
            assert!(perfil.ferramentas.contains(&"Read"), "{} precisa conseguir ler o anexo", perfil.nome);
        }
        assert!(remover_anexo(&p.0, "api.md").unwrap().anexos.is_empty());
        assert!(!previa_prompt(&p.0, &p.0, Papel::Qa).texto.contains("Anexos da Constituição"));
    }

    /// Ponta a ponta: o QA de verdade recebe o segredo no terminal, e o valor não
    /// aparece em nada que o app grava ou mostra. Gasta centavos; rode com:
    /// `cargo test -- --ignored --nocapture qa_mascara_segredo_de_verdade`
    #[test]
    #[ignore]
    fn qa_mascara_segredo_de_verdade() {
        const SEGREDO: &str = "tk-9f8e7d6c5b4a";
        let p = ProjetoTeste::novo("segredo");
        let mut config = armazem::ler_config(&p.0);
        config.equipe.insert(Papel::Qa, crate::modelo::ConfigAgente { modelo: "haiku".into(), ..Default::default() });
        armazem::gravar_config(&p.0, &config).unwrap();
        salvar_ambiente(&p.0, None, &format!("TFL_TOKEN={SEGREDO}\n")).unwrap();
        let id = criar_task(&p.0, "Token disponível").unwrap().task.id;
        salvar_spec(
            &p.0,
            &id,
            "# Token disponível\n\n## Objetivo\nO token de teste está disponível no ambiente.\n\n## Critérios de aceite\n- CA-01: Dado o ambiente de teste, quando se roda `printf %s \"$TFL_TOKEN\"`, então a saída começa com tk-\n",
        )
        .unwrap();
        let mut t = armazem::ler_task(&p.0, &id).unwrap();
        t.etapa = Etapa::Qa;
        armazem::gravar_task(&p.0, &t).unwrap();

        let mut linhas = Vec::new();
        let v = executar(&p.0, &p.0, &id, Acao::Qa, "", |_| {}, || false, |l| linhas.push(l)).expect("o QA deveria responder");
        let estado = armazem::ler_ou_vazio(&armazem::pasta_task(&p.0, &id).unwrap().join("estado.json"));
        println!("progresso: {linhas:#?}");
        println!("resultado: {:#?}", v.task.qa.last().map(|r| &r.resultados));
        println!("custo: US$ {:.4}", v.custo_usd);
        assert!(!estado.contains(SEGREDO), "o segredo vazou para o estado.json");
        assert!(!linhas.iter().any(|l| l.contains(SEGREDO)), "o segredo vazou no progresso");
        assert_eq!(v.task.qa.len(), 1);
    }

    #[test]
    fn pacote_inicial_chega_ao_prompt_dos_agentes() {
        let p = ProjetoTeste::novo("pacote");
        let dir_app = p.0.join("app");
        let v = adicionar_pacote(&dir_app, Some(&p.0)).unwrap();
        for item in &v.pacote {
            let previa = previa_prompt(&p.0, &dir_app, item.papel);
            assert!(previa.conceitos_faltando.is_empty(), "{}", item.nome);
            assert!(previa.partes.iter().any(|x| x.nome == "Conceitos"), "{}", item.nome);
        }
        let solto = p.0.join("sem-preparar");
        std::fs::create_dir_all(&solto).unwrap();
        assert!(adicionar_pacote(&dir_app, Some(&solto)).is_err());
        assert!(!armazem::pasta_memoria(&solto).exists());
    }

    #[test]
    fn previa_do_prompt_junta_artigos_e_conceitos_do_agente() {
        let p = ProjetoTeste::novo("previa");
        let dir_app = p.0.join("app");
        biblioteca::adicionar_exemplo(&dir_app, "tdd").unwrap();
        let mut config = armazem::ler_config(&p.0);
        config.equipe.insert(
            Papel::Desenvolvedor,
            crate::modelo::ConfigAgente { artigos: vec!["Nunca use unwrap fora dos testes.".into()], conceitos: vec!["tdd".into(), "sumiu".into()], ..Default::default() },
        );
        armazem::gravar_config(&p.0, &config).unwrap();
        let previa = previa_prompt(&p.0, &dir_app, Papel::Desenvolvedor);
        assert!(previa.texto.contains("**DEV1.** Nunca use unwrap"));
        assert!(previa.texto.contains("vermelho, verde, refatorar"));
        assert_eq!(previa.conceitos_faltando, vec!["sumiu"]);
        assert!(previa.partes.iter().any(|p| p.nome == "Conceitos" && p.tokens > 0));
        // Ordem de autoridade: Constituição do projeto antes da do agente, conceitos no fim.
        let (c, d, k) = (previa.texto.find("**F1.**").unwrap(), previa.texto.find("**DEV1.**").unwrap(), previa.texto.find("# Conceitos").unwrap());
        assert!(c < d && d < k);
        // Outro agente não recebe nada disso.
        assert!(!previa_prompt(&p.0, &dir_app, Papel::Qa).texto.contains("DEV1"));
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
        let mut t = armazem::ler_task(&p.0, &id).unwrap();
        t.etapa = Etapa::Planejar;
        armazem::gravar_task(&p.0, &t).unwrap();
        let v = salvar_spec(&p.0, &id, "## Critérios de aceite\n- CA-01: Dado x, então y\n## Plano\nMudar o front.\n").unwrap();
        let aviso = v.gate.checagens.iter().find(|c| c.descricao.contains("todos os projetos")).unwrap();
        assert!(!aviso.ok && aviso.detalhe.contains("api"));
        let v = salvar_spec(&p.0, &id, "## Critérios de aceite\n- CA-01: Dado x, então y\n## Plano\nMudar o front e a API (CA-01).\n").unwrap();
        assert!(v.gate.checagens.iter().find(|c| c.descricao.contains("todos os projetos")).unwrap().ok);
    }

    /// Um workspace de teste, apagado no fim (Drop), com os projetos dados.
    struct WorkspaceTeste(PathBuf);
    impl WorkspaceTeste {
        fn novo(nome: &str, projetos: &[&Path]) -> Self {
            let lista: Vec<ProjetoDaTask> = projetos.iter().map(|p| ProjetoDaTask { pasta: p.display().to_string(), papel: String::new() }).collect();
            WorkspaceTeste(workspace::criar(nome, &lista).unwrap())
        }
    }
    impl Drop for WorkspaceTeste {
        fn drop(&mut self) {
            let _ = workspace::apagar(&self.0);
        }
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
        t.execucoes = vec![execucao(crate::modelo::Ferramenta::ClaudeCode, 0.5), execucao(crate::modelo::Ferramenta::CopilotCli, 0.0)];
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
        let v = rodar_verificacao(&w.0, &id, |_| {}, || false).unwrap();
        let r = v.task.verificacao.unwrap();
        assert!(!r.ok && r.saida.contains("ws-api") && r.saida.contains("ws-app"), "{}", r.saida);

        // E a memória pode ir para um projeto só ou para o workspace.
        let mut t = armazem::ler_task(&w.0, &id).unwrap();
        t.etapa = Etapa::Concluida;
        armazem::gravar_task(&w.0, &t).unwrap();
        let item = |titulo: &str, destino: String| ItemMemoria { tipo: crate::modelo::TipoMemoria::Decisao, titulo: titulo.into(), texto: "x".into(), motivo: String::new(), destino };
        assert!(gravar_memoria(&w.0, &id, &[item("Fora", std::env::temp_dir().display().to_string())]).is_err());
        gravar_memoria(&w.0, &id, &[item("Comum", String::new()), item("Só da API", api.0.display().to_string())]).unwrap();
        let da_api = armazem::ler_ou_vazio(&armazem::arquivo_decisoes(&api.0));
        assert!(da_api.contains("Só da API") && da_api.contains("(Fluxo do workspace)") && !da_api.contains("Comum"));
        assert!(workspace::decisoes_em_vigor(&app.0).contains("Comum (workspace Fluxo do workspace)"), "o que é do workspace vale no app");
        assert!(!workspace::decisoes_em_vigor(&app.0).contains("Só da API"));
    }

    #[test]
    fn projeto_cumpre_a_constituicao_do_workspace() {
        let p = ProjetoTeste::novo("ws-membro");
        let git_teste = |args: &[&str]| std::process::Command::new("git").args(args).current_dir(&p.0).output().expect("git instalado");
        git_teste(&["init", "-q"]);
        std::fs::create_dir_all(p.0.join("infra")).unwrap();
        std::fs::write(p.0.join("infra/main.tf"), "x").unwrap();
        let w = WorkspaceTeste::novo("Regras", &[&p.0]);
        armazem::gravar(&armazem::arquivo_constituicao(&w.0), "## Artigos\n- Toda rota tem versão.\n\n## Arquivos protegidos\n- infra/**\n").unwrap();

        let id = criar_task(&p.0, "X").unwrap().task.id;
        let mut t = armazem::ler_task(&p.0, &id).unwrap();
        assert!(t.projetos.is_empty(), "a task continua só do projeto");
        t.etapa = Etapa::Implementar;
        armazem::gravar_task(&p.0, &t).unwrap();
        let gate = abrir_task(&p.0, &id).unwrap().gate;
        assert!(gate.checagens.iter().any(|c| !c.ok && c.detalhe.contains("infra/main.tf")), "{:?}", gate.checagens);
        let prompt = previa_prompt(&p.0, &p.0, Papel::Planejador).texto;
        assert!(prompt.contains("Toda rota tem versão. (workspace Regras)") && prompt.contains("`infra/**`"));
    }

    #[test]
    fn tabela_escapa_barra_vertical() {
        let task = Task { titulo: "T".into(), ..Default::default() };
        let rodada = RodadaQa {
            rodada: 1,
            em: "2026-12-20T10:00:00-03:00".into(),
            resultados: vec![ResultadoCriterio {
                id: "CA-01".into(),
                criterio: "a | b".into(),
                status: StatusCriterio::Passou,
                como: "cargo test".into(),
                evidencia: "ok".into(),
                ..Default::default()
            }],
        };
        let t = tabela_markdown(&task, &rodada);
        assert!(t.contains("a \\| b"));
        assert!(t.contains("✅ Passou"));
    }

    #[test]
    fn adiar_e_resolver_um_criterio_devolve_ele_para_a_correcao() {
        let p = ProjetoTeste::novo("pendencia");
        let id = criar_task(&p.0, "X").unwrap().task.id;
        let mut t = armazem::ler_task(&p.0, &id).unwrap();
        t.etapa = Etapa::Qa;
        t.qa.push(RodadaQa {
            rodada: 1,
            em: agora(),
            resultados: vec![crate::modelo::ResultadoCriterio {
                id: "CA-01".into(),
                criterio: "c".into(),
                status: StatusCriterio::Falhou,
                como: "x".into(),
                evidencia: "y".into(),
                ..Default::default()
            }],
        });
        armazem::gravar_task(&p.0, &t).unwrap();

        assert!(ajustar_criterio(&p.0, &id, "CA-01", AjusteCriterio::Adiado, "  ", TipoPendencia::Externa).is_err(), "adiar pede o motivo");
        let v = ajustar_criterio(&p.0, &id, "CA-01", AjusteCriterio::Adiado, "depende do time de pagamentos", TipoPendencia::Externa).unwrap();
        assert_eq!(v.task.pendencias.len(), 1);
        assert_eq!(v.task.pendencias[0].refere, "CA-01");
        assert!(!v.task.qa[0].resultados[0].precisa_correcao());

        let v = resolver_pendencia(&p.0, &id, "P1", "o time liberou").unwrap();
        assert!(!v.task.pendencias[0].aberta());
        assert!(v.task.qa[0].resultados[0].precisa_correcao(), "voltou a valer");
    }

    #[test]
    fn responder_perguntas_libera_o_gate_e_fica_na_spec_mesmo_com_proposta_antiga() {
        let p = ProjetoTeste::novo("perguntas");
        let id = criar_task(&p.0, "Exportar pedidos").unwrap().task.id;
        salvar_spec(&p.0, &id, "# Exportar\n\n## Objetivo\nExportar.\n\n## Critérios de aceite\n- CA-01: Dado um pedido, quando exporto, então baixa o arquivo\n").unwrap();
        // O Especificador respondeu: uma proposta e duas perguntas.
        let mut t = armazem::ler_task(&p.0, &id).unwrap();
        t.nova_pergunta(Papel::Especificador, "Em que formato?", "muda a biblioteca", vec!["CSV".into(), "Excel".into()]);
        t.nova_pergunta(Papel::Especificador, "Quem pode exportar?", "", vec![]);
        t.proposta = Some(Proposta::Spec { texto: "# Exportar pedidos\n\n## Objetivo\nBaixar os pedidos.\n\n## Critérios de aceite\n- CA-01: Dado um pedido, quando exporto, então baixa o arquivo\n".into(), mudancas: vec![] });
        armazem::gravar_task(&p.0, &t).unwrap();
        assert!(!abrir_task(&p.0, &id).unwrap().gate.passou, "espera as respostas");

        let r = |id: &str, resposta: &str, delegar| RespostaPergunta { id: id.into(), resposta: resposta.into(), delegar };
        assert!(responder_perguntas(&p.0, &id, &[r("Q1", "CSV", false), r("Q2", "  ", false)]).is_err(), "resposta vazia");
        assert_eq!(armazem::ler_task(&p.0, &id).unwrap().perguntas_abertas(), 2, "uma inválida: nenhuma muda");
        assert!(responder_perguntas(&p.0, &id, &[r("Q9", "x", false)]).is_err());

        let v = responder_perguntas(&p.0, &id, &[r("Q1", "CSV", false), r("Q2", "", true)]).unwrap();
        assert!(v.gate.passou, "{:?}", v.gate.checagens);
        assert!(v.spec_md.contains("- [x] Em que formato? → CSV\n- [x] Quem pode exportar? → a critério do agente"));

        // Aplicar a proposta (escrita antes das respostas) não as perde.
        let v = aplicar_proposta(&p.0, &id).unwrap();
        assert!(v.spec_md.contains("Baixar os pedidos.") && v.spec_md.contains("Em que formato? → CSV"));
        // Mudar de ideia troca a resposta, na mesma linha.
        let v = responder_perguntas(&p.0, &id, &[r("Q1", "Excel", false)]).unwrap();
        assert!(v.spec_md.contains("Em que formato? → Excel") && !v.spec_md.contains("→ CSV"));
    }

    #[test]
    fn intervencao_vai_para_a_spec_e_para_o_prompt() {
        let p = ProjetoTeste::novo("intervir");
        let id = criar_task(&p.0, "X").unwrap().task.id;
        let v = intervir(&p.0, &id, "O desconto agora é 15%, não 10%.", true).unwrap();
        assert_eq!(v.task.notas[0].id, "N1");
        assert!(v.spec_md.contains("## Mudanças durante a task"));
        assert!(v.spec_md.contains("O desconto agora é 15%"));
        let v = intervir(&p.0, &id, "Use a lib de datas que já existe.", false).unwrap();
        assert_eq!(v.spec_md.matches("Mudanças durante a task").count(), 1, "só a primeira foi para a spec");

        let task = armazem::ler_task(&p.0, &id).unwrap();
        let spec_md = armazem::ler_spec(&p.0, &id).unwrap();
        let s = spec::analisar(&spec_md);
        let config = ConfigProjeto::default();
        let ctx = Contexto { task: &task, spec_md: &spec_md, spec: &s, config: &config, decisoes: "", diff: None, instrucao: "", variaveis: &[], dados: &[], projetos: "", regras_de_negocio: "", qa_rodando: "", scripts: "", tipos_de_erro: &[] };
        let m = prompts::mensagem(Acao::Especificar, &ctx);
        assert!(m.contains("[N2] Use a lib de datas"));

        desativar_nota(&p.0, &id, "N2").unwrap();
        let task = armazem::ler_task(&p.0, &id).unwrap();
        let ctx = Contexto { task: &task, ..ctx };
        assert!(!prompts::mensagem(Acao::Especificar, &ctx).contains("[N2]"));
    }

    #[test]
    fn excluir_leva_tudo_da_task_e_so_dela() {
        let p = ProjetoTeste::novo("excluir");
        let id = criar_task(&p.0, "Errada").unwrap().task.id;
        let outra = criar_task(&p.0, "Certa").unwrap().task.id;
        for t in [None, Some(id.as_str()), Some(outra.as_str())] {
            ambiente::gravar(&p.0, t, "SENHA=x\n").unwrap();
        }
        apagar_task(&p.0, &id).unwrap();
        assert!(abrir_task(&p.0, &id).is_err());
        let tasks: Vec<String> = armazem::listar_tasks(&p.0).into_iter().map(|t| t.id).collect();
        assert_eq!(tasks, [outra.clone()]);
        assert_eq!(std::fs::read_dir(armazem::pasta_tasks(&p.0)).unwrap().count(), 1, "nada fica para trás");
        assert!(!ambiente::arquivo(&p.0, Some(&id)).unwrap().exists());
        assert!(ambiente::arquivo(&p.0, None).unwrap().exists() && ambiente::arquivo(&p.0, Some(&outra)).unwrap().exists());
        // Um id que não é de task nunca chega a apagar nada.
        assert!(apagar_task(&p.0, "../..").is_err() && apagar_task(&p.0, &id).is_err());
        assert!(armazem::arquivo_config(&p.0).is_file());
    }

    /// Depois da correção, os scripts do QA rodam sozinhos e abrem o gate.
    #[cfg(not(windows))]
    #[test]
    fn scripts_do_qa_rodam_de_novo_sem_ia() {
        let p = ProjetoTeste::novo("scripts");
        let id = criar_task(&p.0, "Frete").unwrap().task.id;
        salvar_spec(&p.0, &id, "# Frete\n\n## Objetivo\nFrete.\n\n## Critérios de aceite\n- CA-01: Dado um pedido, quando fecha, então o frete é 0\n").unwrap();
        armazem::gravar(&armazem::pasta_task(&p.0, &id).unwrap().join("testes/ca-01.sh"), "cat frete.txt; grep -qx 0 frete.txt").unwrap();
        std::fs::write(p.0.join("frete.txt"), "15\n").unwrap();
        let mut t = armazem::ler_task(&p.0, &id).unwrap();
        t.etapa = Etapa::Qa;
        t.qa.push(RodadaQa {
            rodada: 1,
            em: "2026-01-01T10:00:00-03:00".into(),
            resultados: vec![ResultadoCriterio {
                id: "CA-01".into(),
                criterio: "Dado um pedido, quando fecha, então o frete é 0".into(),
                status: StatusCriterio::Falhou,
                como: "fecha um pedido".into(),
                evidencia: "15".into(),
                script: "ca-01.sh".into(),
                ..Default::default()
            }],
        });
        t.codigo_alterado_em = Some("2026-01-01T11:00:00-03:00".into());
        armazem::gravar_task(&p.0, &t).unwrap();

        // O Desenvolvedor recebe o comando do script que reprova.
        let s = spec::analisar(&armazem::ler_spec(&p.0, &id).unwrap());
        let config = ConfigProjeto::default();
        let ctx = Contexto { task: &t, spec_md: "", spec: &s, config: &config, decisoes: "", diff: None, instrucao: "", variaveis: &[], dados: &[], projetos: "", regras_de_negocio: "", qa_rodando: "", scripts: "", tipos_de_erro: &[] };
        assert!(prompts::mensagem(Acao::CorrigirQa, &ctx).contains(&format!("`bash .memoria/tasks/{id}/testes/ca-01.sh`")));

        // Ainda com o defeito: outra rodada, e continua reprovado.
        let v = rodar_scripts_qa(&p.0, &id, "", |_| {}, || false, |_| {}).unwrap();
        assert!(!v.gate.passou && v.task.qa[1].resultados[0].status == StatusCriterio::Falhou);
        // Corrigido: o mesmo script passa, e o gate também.
        std::fs::write(p.0.join("frete.txt"), "0\n").unwrap();
        let v = rodar_scripts_qa(&p.0, &id, "", |_| {}, || false, |_| {}).unwrap();
        let r = &v.task.qa[2].resultados[0];
        assert!(v.gate.passou, "{:?}", v.gate.checagens);
        assert_eq!((r.evidencia.as_str(), r.observacao.as_str()), ("0", "Este mesmo script falhou na rodada 2 e agora passa."));
        assert!(tabela_evidencias(&p.0, &id).unwrap().contains("(script `ca-01.sh`, 2 execuções iguais)"));
        assert!(v.task.execucoes.is_empty(), "sem IA");
        // Parar não deixa uma rodada pela metade.
        assert!(rodar_scripts_qa(&p.0, &id, "", |_| {}, || true, |_| {}).is_err());
        assert_eq!(armazem::ler_task(&p.0, &id).unwrap().qa.len(), 3);
    }

    /// A tabela do QA é sua também: você marca sem o agente, por cima dele, e desfaz.
    #[test]
    fn voce_marca_cada_criterio_passou_com_ressalva_ou_nao() {
        let p = ProjetoTeste::novo("marcas");
        let id = criar_task(&p.0, "Frete").unwrap().task.id;
        salvar_spec(&p.0, &id, "# Frete\n\n## Critérios de aceite\n- CA-01: Dado R$ 100, então o frete é 0\n- CA-02: Dado R$ 99, então o frete é 15\n").unwrap();
        let marcar = |criterio: &str, marca, evidencia: &str, ressalva: &str| marcar_criterio(&p.0, &id, criterio, marca, &prova(evidencia, ressalva));
        assert!(marcar("CA-01", Marca::Passou, "vi", "").unwrap_err().to_string().contains("Especificar"));
        let mut t = armazem::ler_task(&p.0, &id).unwrap();
        t.etapa = Etapa::Qa;
        armazem::gravar_task(&p.0, &t).unwrap();

        // Sem rodada nenhuma, a primeira marca abre uma. Toda marca tem a sua prova.
        for (criterio, marca, evidencia, ressalva) in [("CA-01", Marca::Passou, " ", ""), ("CA-01", Marca::NaoPassou, "", ""), ("CA-01", Marca::Ressalva, "vi", " "), ("CA-09", Marca::Passou, "vi", "")] {
            assert!(marcar(criterio, marca, evidencia, ressalva).is_err(), "{criterio} {marca:?}");
        }
        let v = marcar("CA-02", Marca::Passou, "Fechei um pedido de R$ 99.", "").unwrap();
        assert_eq!((v.task.qa.len(), v.task.qa[0].resultados.len(), v.gate.passou), (1, 1, false));
        // Os passos vão junto, e só saem se você os apagar.
        for (passos, esperado) in [(Some(" 1. Abra /frete "), "1. Abra /frete"), (None, "1. Abra /frete"), (Some(""), "")] {
            let v = marcar_criterio(&p.0, &id, "CA-02", Marca::Passou, &ProvaDaMarca { como_rodar: passos.map(Into::into), ..prova("Fechei um pedido de R$ 99.", "") }).unwrap();
            assert_eq!(v.task.qa[0].resultados[0].como_rodar, esperado);
        }
        // O critério que ainda não entrou na rodada também é para o QA testar.
        let s = spec::analisar(&v.spec_md);
        assert!(conferir_pre_condicoes(Acao::RetestarQa, &v.task, &s).is_ok() && conferir_pre_condicoes(Acao::CorrigirQa, &v.task, &s).is_err());
        let v = marcar("CA-01", Marca::Ressalva, "Vi na tela.", "Só com o cache limpo.").unwrap();
        let r = &v.task.qa[0].resultados;
        assert_eq!((v.task.qa.len(), r[0].id.as_str(), r[0].ajuste, r[0].ressalva.as_str()), (1, "CA-01", AjusteCriterio::ConferidoAMao, "Só com o cache limpo."));
        assert!(v.gate.passou && v.gate.checagens.iter().any(|c| c.detalhe.contains("Com ressalva: CA-01")), "{:?}", v.gate.checagens);
        let tabela = tabela_evidencias(&p.0, &id).unwrap();
        assert!(tabela.contains("| ⚠️ Conferido à mão, com ressalva |  | Vi na tela. **Ressalva:** Só com o cache limpo. |"), "{tabela}");

        // Uma marca troca a outra, e desfazer devolve a linha (aqui, nenhuma).
        let v = marcar("CA-01", Marca::NaoPassou, "O frete veio 15.", "").unwrap();
        let r = &v.task.qa[0].resultados[0];
        assert_eq!((r.status, r.ajuste, r.como.as_str(), r.evidencia.as_str(), r.ressalva.as_str()), (StatusCriterio::Falhou, AjusteCriterio::Nenhum, CONFERIDO_A_MAO, "O frete veio 15.", ""));
        assert!(!v.gate.passou && conferir_pre_condicoes(Acao::CorrigirQa, &v.task, &s).is_ok());
        assert_eq!(marcar("CA-01", Marca::Nenhuma, "", "").unwrap().task.qa[0].resultados.len(), 1);
        assert!(marcar("CA-02", Marca::Nenhuma, "", "").unwrap().task.qa.is_empty());

        // Por cima do agente: o que já passou aceita uma ressalva sem outra prova…
        let mut t = armazem::ler_task(&p.0, &id).unwrap();
        let resposta = serde_json::json!({"resultados": [
            {"id": "CA-01", "status": "passou", "como": "fecha um pedido", "evidencia": "frete 0", "arquivo_script": "ca-01.sh", "como_rodar": "sobra"},
            {"id": "CA-02", "status": "passou", "como": "tela", "evidencia": "15", "como_rodar": "1. Abra /frete\n2. Digite 99", "ressalva": "Sem cupom."},
        ]});
        saidas::aplicar(Acao::Qa, &resposta, &mut t, &s).unwrap();
        armazem::gravar_task(&p.0, &t).unwrap();
        let v = abrir_task(&p.0, &id).unwrap();
        assert_eq!(v.comandos_qa["CA-01"], format!("bash .memoria/tasks/{id}/testes/ca-01.sh"));
        assert_eq!((v.comandos_qa.len(), v.task.qa[0].resultados[0].como_rodar.as_str(), v.task.qa[0].resultados[1].ressalva.as_str()), (1, "", "Sem cupom."));
        assert!(tabela_evidencias(&p.0, &id).unwrap().contains("| ⚠️ Passou com ressalva | `tela` **Para repetir:** 1. Abra /frete 2. Digite 99 | 15 **Ressalva:** Sem cupom. |"), "{}", tabela_evidencias(&p.0, &id).unwrap());
        let v = marcar("CA-01", Marca::Ressalva, "", "Só em reais.").unwrap();
        let r = &v.task.qa[0].resultados[0];
        assert_eq!((r.ajuste, r.evidencia.as_str(), r.script.as_str(), r.ressalva.as_str()), (AjusteCriterio::Nenhum, "frete 0", "ca-01.sh", "Só em reais."));
        // …e se você viu falhar, o script que passava não serve mais de prova.
        let r = marcar("CA-01", Marca::NaoPassou, "Deu 15.", "").unwrap().task.qa[0].resultados[0].clone();
        assert_eq!((r.status, r.script.as_str()), (StatusCriterio::Falhou, ""));
        // Adiar e voltar atrás não apaga a sua marca. Marcar de novo encerra a pendência.
        ajustar_criterio(&p.0, &id, "CA-01", AjusteCriterio::Adiado, "o outro time", TipoPendencia::Externa).unwrap();
        let v = ajustar_criterio(&p.0, &id, "CA-01", AjusteCriterio::Nenhum, "", TipoPendencia::Externa).unwrap();
        assert_eq!(v.task.qa[0].resultados[0].evidencia, "Deu 15.");
        ajustar_criterio(&p.0, &id, "CA-01", AjusteCriterio::Adiado, "o outro time", TipoPendencia::Externa).unwrap();
        let v = marcar("CA-01", Marca::Nenhuma, "", "").unwrap();
        assert!(v.gate.passou && v.task.pendencias.iter().all(|p| !p.aberta()));
        assert_eq!((v.task.qa[0].resultados[0].evidencia.as_str(), v.task.qa[0].resultados[0].script.as_str()), ("frete 0", "ca-01.sh"));
    }

    /// O código mudou depois do QA: marcar um critério não faz os outros valerem.
    #[test]
    fn marcar_depois_de_o_codigo_mudar_abre_outra_rodada() {
        let p = ProjetoTeste::novo("marcas-velhas");
        let id = criar_task(&p.0, "Frete").unwrap().task.id;
        salvar_spec(&p.0, &id, "# Frete\n\n## Critérios de aceite\n- CA-01: um\n- CA-02: dois\n- CA-03: três\n").unwrap();
        let mut t = armazem::ler_task(&p.0, &id).unwrap();
        t.etapa = Etapa::Qa;
        let linha = |id: &str, status, script: &str| ResultadoCriterio { id: id.into(), status, como: "c".into(), evidencia: "e".into(), script: script.into(), ressalva: "r".into(), ..Default::default() };
        t.qa.push(RodadaQa { rodada: 1, em: "2026-01-01T10:00:00-03:00".into(), resultados: vec![linha("CA-01", StatusCriterio::Passou, "ca-01.sh"), linha("CA-02", StatusCriterio::Passou, ""), linha("CA-03", StatusCriterio::Falhou, "")] });
        armazem::gravar_task(&p.0, &t).unwrap();
        marcar_criterio(&p.0, &id, "CA-01", Marca::Ressalva, &prova("", "minha")).unwrap();
        let mut t = armazem::ler_task(&p.0, &id).unwrap();
        t.codigo_alterado_em = Some("2026-01-01T11:00:00-03:00".into());
        armazem::gravar_task(&p.0, &t).unwrap();

        // A prova de antes era de outro código: só com a ressalva, não dá.
        assert!(marcar_criterio(&p.0, &id, "CA-02", Marca::Ressalva, &prova("", "x")).is_err());
        let v = marcar_criterio(&p.0, &id, "CA-02", Marca::Passou, &prova("Testei de novo.", "")).unwrap();
        assert_eq!((v.task.qa.len(), v.gate.qa_velho, v.gate.passou), (2, false, false));
        let r = &v.task.qa[1].resultados;
        assert_eq!((r[0].status, r[0].ressalva.as_str(), r[1].ajuste, r[2].status), (StatusCriterio::NaoTestado, "", AjusteCriterio::ConferidoAMao, StatusCriterio::Falhou));
        assert!(r[0].observacao.contains("rode o script de novo"), "{}", r[0].observacao);
        assert_eq!(v.task.qa[0].resultados[0].ressalva, "minha", "a rodada de antes fica como estava");
        // Desfazer não traz a prova velha de volta.
        for criterio in ["CA-01", "CA-02"] {
            let v = marcar_criterio(&p.0, &id, criterio, Marca::Nenhuma, &prova("", "")).unwrap();
            assert!(v.task.qa[1].resultados.iter().filter(|r| r.id == criterio).all(|r| r.status == StatusCriterio::NaoTestado), "{criterio}");
        }
    }

    /// "Rodar" numa linha da tabela: só aquele script, na mesma rodada.
    #[cfg(not(windows))]
    #[test]
    fn roda_o_script_de_um_criterio_so() {
        let p = ProjetoTeste::novo("um-script");
        let id = criar_task(&p.0, "Frete").unwrap().task.id;
        salvar_spec(&p.0, &id, "# Frete\n\n## Critérios de aceite\n- CA-01: um\n- CA-02: dois\n").unwrap();
        for n in ["01", "02"] {
            armazem::gravar(&armazem::pasta_task(&p.0, &id).unwrap().join(format!("testes/ca-{n}.sh")), &format!("echo rodou >> rodou-{n}.txt; echo saida; test -f certo.txt")).unwrap();
        }
        let mut t = armazem::ler_task(&p.0, &id).unwrap();
        t.etapa = Etapa::Qa;
        let linha = |n: &str, texto: &str| ResultadoCriterio { id: format!("CA-{n}"), criterio: texto.into(), status: StatusCriterio::Falhou, como: "c".into(), evidencia: "e".into(), script: format!("ca-{n}.sh"), ..Default::default() };
        t.qa.push(RodadaQa { rodada: 1, em: "2026-01-01T10:00:00-03:00".into(), resultados: vec![linha("01", "um"), linha("02", "dois")] });
        t.codigo_alterado_em = Some("2026-01-01T11:00:00-03:00".into());
        armazem::gravar_task(&p.0, &t).unwrap();
        std::fs::write(p.0.join("certo.txt"), "").unwrap();
        marcar_criterio(&p.0, &id, "CA-02", Marca::NaoPassou, &prova("Vi falhar.", "")).unwrap();
        let rodar = |criterio: &str, parou: bool| rodar_scripts_qa(&p.0, &id, criterio, |_| {}, || parou, |_| {});

        assert!(rodar("CA-09", false).is_err() && rodar("CA-01", true).is_err());
        let v = rodar("CA-02", false).unwrap();
        let q = v.task.qa.last().unwrap();
        assert!(!p.0.join("rodou-01.txt").exists() && p.0.join("rodou-02.txt").exists());
        // Quem decide agora é o script: a sua marca sai.
        let r = &q.resultados[1];
        assert_eq!((v.task.qa.len(), r.status, r.como.as_str(), r.evidencia.as_str()), (2, StatusCriterio::Passou, "c", "saida"));
        assert!(r.antes_da_marca.is_none() && q.resultados[0].status == StatusCriterio::Falhou && !v.gate.passou);
        // Se o código mudou depois da rodada, um script só não a renova.
        let mut t = v.task;
        t.codigo_alterado_em = Some("2099-01-01T11:00:00-03:00".into());
        armazem::gravar_task(&p.0, &t).unwrap();
        let v = rodar("CA-01", false).unwrap();
        assert!(v.task.qa[1].resultados[0].status == StatusCriterio::Passou && v.gate.qa_velho && !v.gate.passou);
    }

    /// Reiniciar limpa a etapa e as seguintes, devolve o código se você pedir, e se desfaz.
    #[cfg(not(windows))]
    #[test]
    fn reiniciar_volta_a_etapa_e_o_codigo_e_da_para_desfazer() {
        let (p, id) = projeto_com_teste("reiniciar");
        let ler = |arquivo: &str| std::fs::read_to_string(p.0.join(arquivo)).ok();
        agente(&p, &id, Acao::Implementar, "echo 'certo, com a mudança' > soma.txt; echo novo > novo.txt", relato());
        let v = abrir_task(&p.0, &id).unwrap();
        assert!(v.mudancas.arquivos.len() == 2 && v.mudancas.arquivos.iter().all(|a| a.do_agente), "{:?}", v.mudancas);
        assert_eq!(v.diff_estatistica, " novo.txt (novo)\n soma.txt | +1 -1\n");
        assert_eq!(v.codigo_inicial.as_ref().map(|c| c.total), Some(2));
        avancar(&p.0, &id, "").unwrap();
        agente(&p, &id, Acao::Revisar, "", serde_json::json!({"nota": 9, "resumo": "", "achados": [], "perguntas": []}));
        avancar(&p.0, &id, "").unwrap();
        let script = serde_json::json!({"tipo": "sh", "conteudo": "grep certo soma.txt"});
        let antes = agente(&p, &id, Acao::Qa, "", serde_json::json!({"resultados": [{"id": "CA-01", "status": "passou", "como": "c", "evidencia": "e", "observacao": "", "script": script}], "perguntas": []}));
        definir_tags(&p.0, &id, &["frete".into()]).unwrap();
        let testes = armazem::pasta_task(&p.0, &id).unwrap().join("testes");
        assert!(testes.is_dir());

        // Só o QA: a revisão e o código ficam.
        assert!(reiniciar(&p.0, &id, Etapa::Concluida, false, false).is_err() && reiniciar(&p.0, &id, Etapa::Qa, true, false).is_err());
        let v = reiniciar(&p.0, &id, Etapa::Qa, false, false).unwrap();
        assert!(v.task.qa.is_empty() && v.task.revisoes.len() == 1 && v.task.implementacao.is_some() && !testes.exists());
        assert_eq!(v.reinicio.as_ref().map(|r| (r.etapa, r.codigo)), Some((Etapa::Qa, false)));
        // Trocar as tags não impede de desfazer, e elas ficam.
        definir_tags(&p.0, &id, &["outra".into()]).unwrap();
        let v = desfazer_reinicio(&p.0, &id).unwrap();
        assert!(v.gate.passou && testes.is_dir() && v.reinicio.is_none(), "{:?}", v.gate.checagens);
        assert_eq!((v.task.qa.len(), v.task.tags, v.task.execucoes.len()), (1, vec!["outra".to_string()], antes.task.execucoes.len()));

        // Desde Implementar, com o código: a sua mudança num arquivo dele vai e volta junto.
        std::fs::write(p.0.join("soma.txt"), "certo, e meu\n").unwrap();
        let v = reiniciar(&p.0, &id, Etapa::Implementar, true, false).unwrap();
        assert_eq!((ler("soma.txt").unwrap(), ler("novo.txt")), ("certo\n".to_string(), None));
        assert!(v.task.etapa == Etapa::Implementar && v.task.implementacao.is_none() && v.task.revisoes.is_empty() && v.mudancas.arquivos.is_empty());
        assert!(v.reinicio.as_ref().is_some_and(|r| r.codigo) && v.voltar_atras.is_none() && v.codigo_inicial.is_none());
        assert_eq!(v.task.execucoes.len(), antes.task.execucoes.len(), "o que já foi gasto continua contando");
        let v = desfazer_reinicio(&p.0, &id).unwrap();
        assert_eq!((ler("soma.txt").unwrap(), ler("novo.txt").unwrap(), v.task.etapa), ("certo, e meu\n".into(), "novo\n".into(), Etapa::Qa));
        assert_eq!(v.codigo_inicial.map(|c| c.total), Some(2));

        // A task inteira. Depois que ela anda, não se desfaz mais; o código ainda sim.
        let v = reiniciar(&p.0, &id, Etapa::Especificar, true, false).unwrap();
        assert!(v.task.etapa == Etapa::Especificar && v.spec_md.contains("CA-01") && v.reinicio.is_some());
        nova_pendencia(&p.0, &id, TipoPendencia::Externa, "x").unwrap();
        assert!(abrir_task(&p.0, &id).unwrap().reinicio.is_none() && desfazer_reinicio(&p.0, &id).is_err());
        // Spec do zero: volta o modelo em branco.
        let v = reiniciar(&p.0, &id, Etapa::Especificar, false, true).unwrap();
        assert!(!v.spec_md.contains("CA-01: Dado dois números") && v.spec_md.contains("## Critérios de aceite"), "{}", v.spec_md);
        assert!(desfazer_reinicio(&p.0, &id).unwrap().spec_md.contains("CA-01: Dado dois números"));
        assert!(reiniciar(&p.0, &id, Etapa::Qa, false, false).unwrap_err().to_string().contains("ainda não foi feita"));
    }

    /// Reiniciada, a task ainda aceita um reject, e o de antes segue como caso de teste.
    #[test]
    fn reject_depois_de_reiniciar_o_qa() {
        let p = ProjetoTeste::novo("reject-reinicio");
        let id = task_concluida(&p, "Frete").id;
        salvar_spec(&p.0, &id, "# Frete\n\n## Critérios de aceite\n- CA-01: um\n").unwrap();
        registrar_reject(&p.0, &id, "Quebrou.", "CA-01", "").unwrap();
        let v = reiniciar(&p.0, &id, Etapa::Qa, false, false).unwrap();
        assert!(v.task.qa.is_empty() && v.task.rejects_abertos("CA-01").len() == 1);
        let v = registrar_reject(&p.0, &id, "De novo.", "CA-01", "").unwrap();
        assert_eq!((v.task.qa.len(), v.task.qa[0].resultados[0].evidencia.as_str()), (1, "RJ1: Quebrou.\nRJ2: De novo."));
    }

    /// Um projeto no Git com um teste de verdade (passa enquanto soma.txt disser
    /// "certo") e uma task em Implementar. O `claude` dele é de mentira: veja `agente`.
    #[cfg(not(windows))]
    fn projeto_com_teste(nome: &str) -> (ProjetoTeste, String) {
        let p = ProjetoTeste::novo(nome);
        let rodar = |programa: &str, args: &[&str]| assert!(std::process::Command::new(programa).args(args).current_dir(&p.0).status().unwrap().success(), "{programa} {args:?}");
        std::fs::write(p.0.join("soma.txt"), "certo\n").unwrap();
        rodar("git", &["init", "-q", "-b", "main"]);
        rodar("git", &["add", "soma.txt"]);
        rodar("git", &["-c", "user.name=T", "-c", "user.email=t@exemplo.com", "commit", "-q", "-m", "1"]);
        // Quem grava o executável é outro processo: aberto para escrita aqui, ele não rodaria.
        std::fs::write(p.0.join(".memoria/molde.sh"), "#!/bin/sh\ncat > /dev/null\n. ./.memoria/roteiro.sh\n").unwrap();
        rodar("install", &["-m", "755", ".memoria/molde.sh", ".memoria/claude"]);
        let mut config = armazem::ler_config(&p.0);
        config.comando_teste = "grep certo soma.txt".into();
        config.executavel_claude = p.0.join(".memoria/claude").display().to_string();
        armazem::gravar_config(&p.0, &config).unwrap();

        let id = criar_task(&p.0, "Soma").unwrap().task.id;
        salvar_spec(&p.0, &id, "# Soma\n\n## Objetivo\nSomar.\n\n## Critérios de aceite\n- CA-01: Dado dois números, quando soma, então mostra o total\n").unwrap();
        let mut t = armazem::ler_task(&p.0, &id).unwrap();
        t.etapa = Etapa::Implementar;
        armazem::gravar_task(&p.0, &t).unwrap();
        (p, id)
    }

    /// Prepara a próxima execução: o agente roda `faz` na pasta do projeto e responde.
    #[cfg(not(windows))]
    fn roteiro(p: &ProjetoTeste, faz: &str, resposta: serde_json::Value) {
        let evento = serde_json::json!({"type": "result", "is_error": false, "structured_output": resposta, "total_cost_usd": 0, "duration_ms": 1, "usage": {}});
        std::fs::write(p.0.join(".memoria/roteiro.sh"), format!("{faz}\ncat <<'FIM'\n{evento}\nFIM\n")).unwrap();
    }

    #[cfg(not(windows))]
    fn agente(p: &ProjetoTeste, id: &str, acao: Acao, faz: &str, resposta: serde_json::Value) -> VisaoTask {
        roteiro(p, faz, resposta);
        executar(&p.0, &p.0, id, acao, "", |_| {}, || false, |_| {}).unwrap_or_else(|e| panic!("{}: {e}", acao.id()))
    }

    #[cfg(not(windows))]
    fn relato() -> serde_json::Value {
        serde_json::json!({"resumo": "Feito.", "arquivos_alterados": ["soma.txt"], "testes_rodados": "", "pendencias": [], "perguntas": []})
    }

    /// Uma correção em Revisar ou no QA quebra os testes do projeto: o app roda os testes
    /// sozinho, e a task não termina sem eles.
    #[cfg(not(windows))]
    #[test]
    fn correcao_que_quebra_os_testes_trava_em_revisar_e_no_qa() {
        let (p, id) = projeto_com_teste("quebra");
        let passaram = |v: &VisaoTask| v.task.verificacao.as_ref().map(|x| x.ok);
        let valida = |v: &VisaoTask, descricao: &str| v.gate.checagens.iter().any(|c| c.descricao == descricao && c.ok);
        let revisao = |achados: serde_json::Value| serde_json::json!({"nota": 9, "resumo": "", "achados": achados, "perguntas": []});

        // Os testes rodam depois do Desenvolvedor: a etapa já sai liberada.
        let v = agente(&p, &id, Acao::Implementar, "echo 'certo, com a mudança' > soma.txt", relato());
        assert!(v.gate.passou && passaram(&v) == Some(true), "{:?}", v.gate.checagens);
        avancar(&p.0, &id, "").unwrap();

        // Revisar: a correção de um achado quebra os testes. (As datas têm segundos: `sleep`.)
        let achado = serde_json::json!([{"severidade": "importante", "arquivo": "soma.txt", "linha": 1, "problema": "p", "cenario": "c", "sugestao": "s", "regra": "", "tipo": "", "licao": ""}]);
        agente(&p, &id, Acao::Revisar, "", revisao(achado));
        decidir_achado(&p.0, &id, "R1-01", DecisaoAchado::Aceito, "", TipoPendencia::Externa).unwrap();
        let v = agente(&p, &id, Acao::CorrigirRevisao, "sleep 1.1; echo errado > soma.txt", relato());
        assert!(passaram(&v) == Some(false) && v.gate.falta_verificar && !valida(&v, "Revisão depois da última mudança"), "{:?}", v.gate.checagens);
        // Desfeita, o código volta a ser o que o Revisor viu; os testes é que rodaram no outro.
        let v = desfazer_execucao(&p.0, &id, false).unwrap();
        assert!(v.gate.falta_verificar && valida(&v, "Revisão depois da última mudança"), "{:?}", v.gate.checagens);
        desfazer_execucao(&p.0, &id, true).unwrap();
        // Uma revisão sem achados não esconde os testes quebrados.
        let v = agente(&p, &id, Acao::Revisar, "", revisao(serde_json::json!([])));
        assert!(v.gate.falta_verificar && avancar(&p.0, &id, "").is_err(), "{:?}", v.gate.checagens);
        // Corrigir os testes não obriga a voltar para Implementar.
        let v = agente(&p, &id, Acao::CorrigirVerificacao, "sleep 1.1; echo 'certo de novo' > soma.txt", relato());
        assert!(passaram(&v) == Some(true) && !v.gate.falta_verificar && !v.gate.passou, "{:?}", v.gate.checagens);
        assert!(agente(&p, &id, Acao::Revisar, "", revisao(serde_json::json!([]))).gate.passou);
        avancar(&p.0, &id, "").unwrap();

        // QA: o mesmo com a correção de um critério.
        let script = serde_json::json!({"tipo": "sh", "conteudo": "grep total soma.txt"});
        let v = agente(&p, &id, Acao::Qa, "", serde_json::json!({"resultados": [{"id": "CA-01", "status": "passou", "como": "c", "evidencia": "e", "observacao": "", "script": script}], "perguntas": []}));
        assert!(v.task.qa[0].resultados[0].status == StatusCriterio::Falhou && !v.gate.falta_verificar && !v.gate.qa_velho);
        let v = agente(&p, &id, Acao::CorrigirQa, "sleep 1.1; echo 'errado, com o total' > soma.txt", relato());
        assert!(v.gate.falta_verificar && v.gate.qa_velho, "{:?}", v.gate.checagens);
        let v = rodar_scripts_qa(&p.0, &id, "", |_| {}, || false, |_| {}).unwrap();
        assert!(v.task.qa[1].resultados[0].status == StatusCriterio::Passou && !v.gate.qa_velho && avancar(&p.0, &id, "").is_err(), "{:?}", v.gate.checagens);
        let v = agente(&p, &id, Acao::CorrigirVerificacao, "echo 'certo, com o total' > soma.txt", relato());
        assert!(!v.gate.falta_verificar && v.gate.qa_velho, "{:?}", v.gate.checagens);
        assert!(rodar_scripts_qa(&p.0, &id, "", |_| {}, || false, |_| {}).unwrap().gate.passou);
        assert_eq!(avancar(&p.0, &id, "").unwrap().task.etapa, Etapa::Concluida);
    }

    fn mudar_config(p: &ProjetoTeste, mudar: impl FnOnce(&mut ConfigProjeto)) {
        let mut c = armazem::ler_config(&p.0);
        mudar(&mut c);
        salvar_config(&p.0, c).unwrap();
    }

    #[cfg(not(windows))]
    #[test]
    fn cada_acao_pode_ter_o_seu_modelo() {
        let (p, id) = projeto_com_teste("modelo-acao");
        mudar_config(&p, |c| {
            let dev = c.equipe.entry(Papel::Desenvolvedor).or_default();
            dev.modelo = "opus".into();
            dev.por_acao.insert("corrigir_verificacao".into(), crate::modelo::ModeloDaAcao { modelo: "haiku".into(), esforco: String::new() });
        });
        let args = || std::fs::read_to_string(p.0.join(".memoria/args")).unwrap();
        let v = agente(&p, &id, Acao::Implementar, "echo \"$@\" > .memoria/args; echo errado > soma.txt", relato());
        assert!(args().contains("--model opus") && v.task.execucoes[0].modelo == "opus");
        let v = agente(&p, &id, Acao::CorrigirVerificacao, "echo \"$@\" > .memoria/args; echo certo > soma.txt", relato());
        assert!(args().contains("--model haiku") && v.task.execucoes[1].modelo == "haiku");
    }

    #[cfg(not(windows))]
    #[test]
    fn o_teto_para_antes_de_rodar_e_voce_libera() {
        let (p, id) = projeto_com_teste("teto");
        agente(&p, &id, Acao::Implementar, "", relato());
        let mut t = armazem::ler_task(&p.0, &id).unwrap();
        t.execucoes[0].custo_usd = 2.0;
        armazem::gravar_task(&p.0, &t).unwrap();
        assert_eq!(abrir_task(&p.0, &id).unwrap().teto_usd, 0.0, "sem teto, por padrão");

        mudar_config(&p, |c| c.teto_usd = 1.5);
        let rodar = || executar(&p.0, &p.0, &id, Acao::Implementar, "", |_| {}, || false, |_| {});
        assert!(rodar().unwrap_err().to_string().contains("teto"));
        assert!(liberar_teto(&p.0, &id, 1.9).is_err(), "menos do que já gastou");
        assert_eq!(liberar_teto(&p.0, &id, 3.0).unwrap().teto_usd, 3.0);
        rodar().unwrap();
        mudar_config(&p, |c| c.teto_usd = 0.0);
        assert_eq!(abrir_task(&p.0, &id).unwrap().teto_usd, 0.0, "sem teto no projeto, o da task não vale");
        let mut c = armazem::ler_config(&p.0);
        c.teto_usd = -1.0;
        assert!(salvar_config(&p.0, c).is_err());
    }

    /// Uma queda de conexão é repetida, e o que já foi gasto entra na conta.
    #[cfg(not(windows))]
    #[test]
    fn queda_de_rede_tenta_de_novo_sozinho() {
        let (p, id) = projeto_com_teste("rede");
        let queda = r#"{"type":"result","is_error":true,"result":"API Error: Connection error. (ECONNRESET)","total_cost_usd":0.5,"usage":{"input_tokens":10}}"#;
        let faz = format!("n=$(cat .memoria/n 2>/dev/null || echo 0); echo $((n+1)) > .memoria/n\nif [ $n -lt 1 ]; then echo 'certo, pela metade' > soma.txt; echo '{queda}'; exit 1; fi");
        let v = agente(&p, &id, Acao::Implementar, &faz, relato());
        assert_eq!(v.task.execucoes.len(), 1);
        assert!(v.task.execucoes[0].ok && v.task.execucoes[0].custo_usd == 0.5 && v.task.interrompida.is_none());

        // Sem novas tentativas, a queda aparece, e a próxima execução continua dali.
        mudar_config(&p, |c| c.tentativas = 0);
        std::fs::remove_file(p.0.join(".memoria/n")).unwrap();
        roteiro(&p, &faz, relato());
        assert!(executar(&p.0, &p.0, &id, Acao::Implementar, "", |_| {}, || false, |_| {}).is_err());
        let i = armazem::ler_task(&p.0, &id).unwrap().interrompida.unwrap();
        assert_eq!((i.acao.as_str(), i.arquivos), ("implementar", vec![]), "o arquivo já estava assim: nada a retomar nele");
    }

    #[cfg(not(windows))]
    #[test]
    fn a_proxima_execucao_sabe_onde_a_outra_parou() {
        let (p, id) = projeto_com_teste("retomar");
        std::fs::write(p.0.join(".memoria/molde2.sh"), "#!/bin/sh\ncat > ./.memoria/entrada\n. ./.memoria/roteiro.sh\n").unwrap();
        assert!(std::process::Command::new("install").args(["-m", "755", ".memoria/molde2.sh", ".memoria/claude"]).current_dir(&p.0).status().unwrap().success());
        roteiro(&p, "echo 'certo, pela metade' > soma.txt; exit 1", relato());
        assert!(executar(&p.0, &p.0, &id, Acao::Implementar, "", |_| {}, || true, |_| {}).is_err());
        let i = abrir_task(&p.0, &id).unwrap().task.interrompida.unwrap();
        assert_eq!((i.motivo.as_str(), i.arquivos.join(",").contains("soma.txt")), ("o dev parou", true), "{:?}", i.arquivos);

        let entrada = || std::fs::read_to_string(p.0.join(".memoria/entrada")).unwrap();
        let v = agente(&p, &id, Acao::Implementar, "", relato());
        assert!(entrada().contains("Execução anterior interrompida") && entrada().contains("soma.txt"));
        assert!(v.task.interrompida.is_none());
        agente(&p, &id, Acao::Implementar, "", relato());
        assert!(!entrada().contains("Execução anterior interrompida"));
    }

    /// Lint e tipos rodam junto dos testes, e o gate diz qual falhou.
    #[cfg(not(windows))]
    #[test]
    fn checagens_do_projeto_travam_como_os_testes() {
        let (p, id) = projeto_com_teste("checagens");
        let checagem = |nome: &str, comando: &str| crate::modelo::ChecagemDoProjeto { nome: nome.into(), comando: comando.into() };
        mudar_config(&p, |c| c.checagens = vec![checagem("Lint", "grep -q lint soma.txt"), checagem("Vazia", " ")]);
        let v = rodar_verificacao(&p.0, &id, |_| {}, || false).unwrap();
        let r = v.task.verificacao.as_ref().unwrap();
        assert_eq!(r.partes.iter().map(|x| (x.nome.as_str(), x.ok)).collect::<Vec<_>>(), [("Lint", false), ("Testes", true)]);
        assert!(!v.gate.passou && v.gate.checagens[0].detalhe == "Não passou: Lint.", "{:?}", v.gate.checagens);
        // Sem comando de teste, só elas valem.
        mudar_config(&p, |c| c.comando_teste.clear());
        std::fs::write(p.0.join("soma.txt"), "lint\n").unwrap();
        assert!(rodar_verificacao(&p.0, &id, |_| {}, || false).unwrap().gate.passou);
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
        assert!(g.checagens.iter().any(|c| c.descricao == "Nenhuma migração apaga dados" && c.nivel == Nivel::Aviso));
    }

    #[test]
    fn o_tipo_troca_o_modelo_da_spec_em_branco() {
        let p = ProjetoTeste::novo("tipo");
        let id = criar_task(&p.0, "Erro no total").unwrap().task.id;
        let v = definir_tipo(&p.0, &id, TipoDaTask::Bug).unwrap();
        assert!(v.spec_md.contains("## Como reproduzir") && v.spec_md.find("## Como reproduzir") < v.spec_md.find("## Critérios de aceite"));
        let v = definir_tipo(&p.0, &id, TipoDaTask::Endpoint).unwrap();
        assert!(v.spec_md.contains("## Contrato") && !v.spec_md.contains("## Como reproduzir"));
        // Muda o tamanho e o tipo continua no modelo.
        assert!(definir_pequena(&p.0, &id, true).unwrap().spec_md.contains("## Contrato"));
        salvar_spec(&p.0, &id, "# Meu texto\n").unwrap();
        assert_eq!(definir_tipo(&p.0, &id, TipoDaTask::Tela).unwrap().spec_md, "# Meu texto\n");
    }

    #[test]
    fn dividir_reparte_os_criterios_e_a_segunda_espera_a_primeira() {
        let p = ProjetoTeste::novo("dividir");
        let id = criar_task(&p.0, "Cadastro").unwrap().task.id;
        let texto = "# Cadastro\n\n## Contexto\nLoja.\n\n## Objetivo\nCadastrar.\n\n## Critérios de aceite\n- CA-01: Dado a, quando b, então c\n- CA-02 [http]: Dado d, quando e, então f\n- CA-03: Dado g, quando h, então i\n\n## Fora do escopo\n- \n\n## Plano\n";
        salvar_spec(&p.0, &id, texto).unwrap();
        let parte = |titulo: &str, criterios: &[&str]| ParteDaTask { titulo: titulo.into(), criterios: criterios.iter().map(|c| c.to_string()).collect() };
        for ruim in [vec![parte("", &["CA-01", "CA-02", "CA-03"])], vec![parte("", &["CA-01"]), parte("B", &["CA-02"])], vec![parte("", &["CA-01", "CA-03"]), parte(" ", &["CA-02"])]] {
            assert!(dividir_task(&p.0, &id, &ruim).is_err());
        }
        assert_eq!(armazem::listar_tasks(&p.0).len(), 1, "nada foi criado pela metade");

        definir_tags(&p.0, &id, &["loja".to_string()]).unwrap();
        let v = dividir_task(&p.0, &id, &[parte("", &["CA-01"]), parte("API", &["CA-02"]), parte("Tela", &["CA-03"])]).unwrap();
        assert_eq!(v.criterios.len(), 1);
        assert!(v.spec_md.contains("- API (fica para 002-api)"), "{}", v.spec_md);
        assert_eq!(v.partes_seguintes.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["002-api"]);
        let api = abrir_task(&p.0, "002-api").unwrap();
        assert!(api.spec_md.starts_with("# API\n") && api.spec_md.contains("- CA-01 [http]: Dado d") && api.spec_md.contains("Cadastrar."), "{}", api.spec_md);
        assert_eq!(armazem::ler_task(&p.0, "003-tela").unwrap().depende_de.as_deref(), Some("002-api"));
        assert_eq!(api.task.tags, ["loja"], "as partes ficam na categoria da task");

        // Só trava antes do código, e só enquanto a anterior não terminou.
        let trava = || !abrir_task(&p.0, "002-api").unwrap().gate.checagens.iter().filter(|c| c.descricao == "A task anterior terminou").all(|c| c.ok);
        assert!(!trava(), "em Especificar dá para seguir");
        let mut t = armazem::ler_task(&p.0, "002-api").unwrap();
        t.etapa = Etapa::Planejar;
        armazem::gravar_task(&p.0, &t).unwrap();
        assert!(trava());
        let mut t = armazem::ler_task(&p.0, &id).unwrap();
        t.etapa = Etapa::Concluida;
        armazem::gravar_task(&p.0, &t).unwrap();
        assert!(!trava());
    }

    #[cfg(not(windows))]
    #[test]
    fn piloto_segue_ate_precisar_de_voce() {
        let (p, id) = projeto_com_teste("piloto");
        // O mesmo agente falso serve a todos: cada um lê o que é seu da resposta.
        let tudo = serde_json::json!({
            "resumo": "Feito.", "arquivos_alterados": ["soma.txt"], "testes_rodados": "", "pendencias": [], "perguntas": [], "nota": 9, "achados": [],
            "resultados": [{"id": "CA-01", "status": "passou", "como": "c", "evidencia": "e", "observacao": "", "script": {"tipo": "sh", "conteudo": "grep certo soma.txt"}}]
        });
        roteiro(&p, "echo 'certo, novo' > soma.txt", tudo);
        let v = seguir_sozinho(&p.0, &p.0, &id, |_| {}, || false, |_| {}).unwrap();
        assert_eq!(v.task.etapa, Etapa::Qa, "não conclui sozinho");
        assert_eq!(v.task.execucoes.iter().map(|e| e.acao.as_str()).collect::<Vec<_>>(), ["implementar", "revisar", "qa"]);
        assert!(v.gate.passou && v.task.historico.last().unwrap().texto.contains("Piloto automático parou: tudo passou"));

        // Os testes quebram: ele tenta corrigir uma vez e para.
        voltar_para(&p.0, &id, Etapa::Implementar).unwrap();
        std::fs::write(p.0.join("soma.txt"), "x\n").unwrap();
        roteiro(&p, "echo errado > soma.txt", relato());
        let v = seguir_sozinho(&p.0, &p.0, &id, |_| {}, || false, |_| {}).unwrap();
        assert_eq!((v.task.etapa, v.task.execucoes.len()), (Etapa::Implementar, 4));
    }

    /// Com a cópia, o agente, os testes e o diff são dela; a pasta do projeto não muda.
    #[cfg(not(windows))]
    #[test]
    fn a_task_trabalha_na_copia_do_codigo() {
        let (p, id) = projeto_com_teste("na-copia");
        mudar_config(&p, |c| c.comando_copia = "echo pronto > preparada.txt; echo preparada.txt >> .git/info/exclude 2>/dev/null; true".into());
        let v = criar_copia(&p.0, &id, "task/x", |_| {}, || false, |_| {}).unwrap();
        let copia = PathBuf::from(&v.task.copias[0].pasta);
        assert!(copia.join("preparada.txt").is_file() && v.branch.as_deref() == Some("task/x"));
        std::fs::remove_file(copia.join("preparada.txt")).unwrap();

        let v = agente(&p, &id, Acao::Implementar, "echo 'certo, na cópia' > soma.txt", relato());
        assert!(v.gate.passou, "{:?}", v.gate.checagens);
        assert_eq!(std::fs::read_to_string(p.0.join("soma.txt")).unwrap(), "certo\n");
        assert_eq!(std::fs::read_to_string(copia.join("soma.txt")).unwrap(), "certo, na cópia\n");
        assert!(v.diff_estatistica.contains("soma.txt"), "{}", v.diff_estatistica);
        // Desfazer também é na cópia.
        desfazer_execucao(&p.0, &id, false).unwrap();
        assert_eq!(std::fs::read_to_string(copia.join("soma.txt")).unwrap(), "certo\n");

        assert!(apagar_task(&p.0, &id).is_err());
        let v = tirar_copia(&p.0, &id).unwrap();
        assert!(v.task.copias.is_empty() && !copia.exists() && armazem::arquivo_config(&p.0).is_file());
        apagar_task(&p.0, &id).unwrap();
    }

    /// Você muda o código fora do app: o gate percebe pelo conteúdo e diz o arquivo.
    #[cfg(not(windows))]
    #[test]
    fn mudanca_a_mao_trava_ate_rodar_de_novo() {
        let (p, id) = projeto_com_teste("a-mao");
        let soma = |texto: &str| std::fs::write(p.0.join("soma.txt"), texto).unwrap();
        let gate = || abrir_task(&p.0, &id).unwrap().gate;
        assert!(rodar_verificacao(&p.0, &id, |_| {}, || false).unwrap().gate.passou);

        soma("errado\n");
        let g = gate();
        assert_eq!(g.checagens.iter().find(|c| !c.ok).unwrap().detalhe, "Mudou depois da verificação: soma.txt. Rode de novo.");
        assert!(!g.passou && g.falta_verificar && avancar(&p.0, &id, "").is_err());
        soma("certo\n");
        assert!(gate().passou, "de volta ao que os testes viram, sem rodar nada");
        // Parar os testes não vale como rodar, nem apaga o resultado anterior.
        soma("certo, de outro jeito\n");
        assert!(rodar_verificacao(&p.0, &id, |_| {}, || true).is_err_and(|e| e.to_string().contains("continua como estava")));
        assert!(!gate().passou && armazem::ler_task(&p.0, &id).unwrap().verificacao.is_some_and(|v| v.ok));
        assert!(rodar_verificacao(&p.0, &id, |_| {}, || false).unwrap().gate.passou);
    }

    #[cfg(not(windows))]
    #[test]
    fn parar_os_testes_nao_perde_o_trabalho_do_desenvolvedor() {
        let (p, id) = projeto_com_teste("parar");
        roteiro(&p, "echo 'certo, com a mudança' > soma.txt", relato());
        let parou = std::cell::Cell::new(false);
        let mut linhas = Vec::new();
        let v = executar(&p.0, &p.0, &id, Acao::Implementar, "", |_| {}, || parou.get(), |l| {
            parou.set(parou.get() || l.starts_with("Rodando os testes do projeto"));
            linhas.push(l);
        })
        .unwrap();
        assert!(v.task.implementacao.is_some() && v.task.execucoes[0].ok && v.voltar_atras.is_some());
        assert!(v.task.verificacao.is_none() && v.gate.falta_verificar);
        assert!(linhas.last().unwrap().starts_with("Você parou os testes do projeto"), "{linhas:?}");

        // Ele parou para perguntar: você vê a pergunta na hora, e o gate cobra os testes.
        let mut pergunta = relato();
        pergunta["perguntas"] = serde_json::json!([{"texto": "Arredonda como?", "motivo": "", "opcoes": []}]);
        let v = agente(&p, &id, Acao::Implementar, "", pergunta);
        assert!(v.task.perguntas_abertas() == 1 && v.task.verificacao.is_none() && v.gate.falta_verificar);

        // Sem comando de teste, não há o que rodar nem o que cobrar.
        let mut config = armazem::ler_config(&p.0);
        config.comando_teste.clear();
        armazem::gravar_config(&p.0, &config).unwrap();
        let v = agente(&p, &id, Acao::Implementar, "", relato());
        assert!(v.task.verificacao.is_none() && !v.gate.falta_verificar);
    }

    /// Uma task já concluída, para os testes dos scripts pedidos.
    fn task_concluida(p: &ProjetoTeste, titulo: &str) -> Task {
        let id = criar_task(&p.0, titulo).unwrap().task.id;
        let mut t = armazem::ler_task(&p.0, &id).unwrap();
        t.etapa = Etapa::Concluida;
        armazem::gravar_task(&p.0, &t).unwrap();
        t
    }

    /// O QA do time devolve uma task concluída: o critério cai, a correção recebe o relato e
    /// o QA do app tem que reproduzir o caso para aprovar de novo.
    #[test]
    fn reject_derruba_o_criterio_e_traz_a_task_de_volta_ao_qa() {
        let p = ProjetoTeste::novo("reject");
        let mut t = task_concluida(&p, "Frete");
        let id = t.id.clone();
        salvar_spec(&p.0, &id, "# Frete\n\n## Critérios de aceite\n- CA-01: Dado R$ 100, então o frete é 0\n- CA-02: Dado R$ 99, então o frete é 15\n\n## Plano\nFeito.\n").unwrap();
        let testado = |lista: &[&str]| {
            let itens: Vec<_> = lista.iter().map(|id| serde_json::json!({"id": id, "status": "passou", "como": "script", "evidencia": "ok", "arquivo_script": "x.sh"})).collect();
            serde_json::json!({ "resultados": itens })
        };
        let spec_atual = || spec::analisar(&armazem::ler_spec(&p.0, &id).unwrap());
        saidas::aplicar(Acao::Qa, &testado(&["CA-01", "CA-02"]), &mut t, &spec_atual()).unwrap();
        t.qa[0].em = "2026-01-01T10:00:00-03:00".into();
        armazem::gravar_task(&p.0, &t).unwrap();
        let mensagem = |task: &Task, acao| {
            let (s, config) = (spec_atual(), ConfigProjeto::default());
            prompts::mensagem(acao, &Contexto { task, spec_md: "", spec: &s, config: &config, decisoes: "", diff: None, instrucao: "", variaveis: &[], dados: &[], projetos: "", regras_de_negocio: "", qa_rodando: "", scripts: "", tipos_de_erro: &[] })
        };

        for (texto, criterio) in [("  ", "CA-02"), ("x", "CA-09"), ("x", "")] {
            assert!(registrar_reject(&p.0, &id, texto, criterio, " ").is_err(), "{texto} {criterio}");
        }
        let v = registrar_reject(&p.0, &id, "Com cupom, o frete fica negativo.", "CA-02", "").unwrap();
        assert_eq!((v.task.etapa, v.task.qa.len(), v.gate.passou), (Etapa::Qa, 2, false));
        let r = &v.task.qa[1].resultados;
        assert_eq!((r[0].status, r[0].observacao.as_str()), (StatusCriterio::Passou, "(da rodada 1)"));
        assert_eq!((r[1].status, r[1].como.as_str(), r[1].evidencia.as_str(), r[1].script.as_str()), (StatusCriterio::Falhou, REJEITADO, "RJ1: Com cupom, o frete fica negativo.", ""));
        assert_eq!(v.task.qa[1].em, v.task.qa[0].em, "o código testado é o mesmo: a data não muda");
        assert!(v.task.qa[0].resultados.iter().all(|r| r.status == StatusCriterio::Passou), "o que já foi provado fica como estava");

        // Outro reject, que a spec não previa: critério novo, na mesma rodada.
        let v = registrar_reject(&p.0, &id, "Sem CEP, a tela trava.", "", "[http] Dado um pedido sem CEP,\n então pede o CEP").unwrap();
        assert!(v.spec_md.contains("- CA-02: Dado R$ 99, então o frete é 15\n- CA-03: [http] Dado um pedido sem CEP, então pede o CEP\n\n## Plano"), "{}", v.spec_md);
        let novo = &v.task.qa[1].resultados[2];
        assert_eq!((v.task.qa.len(), novo.id.as_str(), novo.criterio.as_str()), (2, "CA-03", "Dado um pedido sem CEP, então pede o CEP"));

        // O Desenvolvedor recebe cada relato uma vez, com a ordem de achar a causa primeiro.
        let m = mensagem(&v.task, Acao::CorrigirQa);
        assert!(m.matches("o frete fica negativo").count() == 1 && m.contains("Sem CEP") && m.contains("ache a causa antes") && !m.contains("- CA-01"), "{m}");
        // O QA testa só os rejeitados e tem que reproduzir os casos.
        let m = mensagem(&v.task, Acao::RetestarQa);
        assert!(m.contains("- RJ1 (CA-02): Com cupom") && m.contains("- RJ2 (CA-03): Sem CEP") && !m.contains("- CA-01"), "{m}");
        let historico = crate::painel::resumo(&p.0).unwrap().historico;
        assert_eq!(historico.iter().filter(|l| l.tipo == "qa").count(), 1, "registrar um reject não é uma rodada de testes");

        // Testado de novo: os rejects estão resolvidos, e seguem como caso de teste.
        let mut t = v.task;
        saidas::aplicar(Acao::RetestarQa, &testado(&["CA-02", "CA-03"]), &mut t, &spec_atual()).unwrap();
        assert!(t.rejects_abertos("CA-02").is_empty() && conferir_pre_condicoes(Acao::CorrigirQa, &t, &spec_atual()).is_err());
        assert!(mensagem(&t, Acao::Qa).contains("- RJ1 (CA-02): Com cupom"));
        armazem::gravar_task(&p.0, &t).unwrap();
        assert!(tabela_evidencias(&p.0, &id).unwrap().contains("- RJ2 (CA-03): Sem CEP, a tela trava."));
        // Rejeitado outra vez: rodada nova, só com o relato novo.
        let v = registrar_reject(&p.0, &id, "O cupom some.", "CA-02", "").unwrap();
        assert_eq!((v.task.qa.len(), v.task.qa[3].resultados[1].evidencia.as_str()), (4, "RJ3: O cupom some."));

        // Antes do QA não há o que rejeitar.
        voltar_para(&p.0, &id, Etapa::Revisar).unwrap();
        assert!(registrar_reject(&p.0, &id, "x", "CA-02", "").unwrap_err().to_string().contains("Revisar"));
    }

    /// Do JSON do Roteirista ao script rodado com argumentos: simular não muda nada,
    /// rodar muda, o segredo não aparece e a falha volta no próximo pedido.
    #[cfg(not(windows))]
    #[test]
    fn script_pedido_simula_roda_e_apaga() {
        let p = ProjetoTeste::novo("pedido");
        let mut t = task_concluida(&p, "Tela nova");
        let id = t.id.clone();
        ambiente::gravar(&p.0, None, "DB_SENHA=s3nh4-secreta\n").unwrap();
        let vars = ambiente::carregar(&p.0, &id).unwrap();
        let conteudo = "for a in \"$@\"; do case $a in --tela=*) tela=${a#*=};; --simular=true) s=1;; esac; done\necho \"INSERT '$tela' com $DB_SENHA\"\n[ \"$s\" ] || echo \"$tela\" >> banco.txt\n[ \"$tela\" != ruim ]\n";
        let escrever = |t: &mut Task, conteudo: &str, variavel: &str| {
            let mut v = serde_json::json!({"scripts": [{"nome": "Inserir Configuração", "titulo": "T", "descricao": "D", "tipo": "sh", "conteudo": conteudo, "variaveis": [variavel], "observacao": "",
                "argumentos": [{"nome": "tela", "descricao": "", "tipo": "texto", "opcoes": [], "padrao": "clientes", "obrigatorio": true}]}]});
            let r = Rodador { projeto: &p.0, codigo: &p.0, playwright: None, task_id: &id, vars: &vars, ao_iniciar: &|_| {}, deve_parar: &|| false };
            scripts_da_task::gravar_resposta(&r, &mut v, &mut |_| {}).unwrap();
            saidas::aplicar(Acao::Scripts, &v, t, &spec::analisar("")).unwrap();
            armazem::gravar_task(&p.0, t).unwrap();
        };
        escrever(&mut t, conteudo, "DB_SENHA");
        let s = &t.scripts[0];
        assert_eq!((s.nome.as_str(), s.arquivo.as_str(), s.simula, s.problema.as_str()), ("inserir-configuracao", "inserir-configuracao.sh", true, ""));

        let rodar = |tela: &str, simular| rodar_script(&p.0, &id, "inserir-configuracao", &BTreeMap::from([("tela".to_string(), tela.to_string())]), simular, |_| {}, || false, |_| {});
        let u = rodar("Relação de clientes", true).unwrap().task.scripts[0].ultima.clone().unwrap();
        assert_eq!((u.ok, u.simulacao, u.saida.as_str()), (true, true, "INSERT 'Relação de clientes' com ‹DB_SENHA›"));
        assert!(!p.0.join("banco.txt").exists(), "simular não muda nada");
        assert!(rodar("Relação de clientes", false).unwrap().task.scripts[0].ultima.as_ref().unwrap().ok);
        assert_eq!(std::fs::read_to_string(p.0.join("banco.txt")).unwrap(), "Relação de clientes\n", "roda uma vez só");
        assert!(rodar("", false).is_err(), "argumento obrigatório");

        // Falhou: o próximo pedido leva a saída. Mudou o script: o mesmo nome troca o de antes.
        let v = rodar("ruim", false).unwrap();
        assert!(!v.task.scripts[0].ultima.as_ref().unwrap().ok);
        let bloco = prompts::bloco_scripts_da_task(&v.task, &["DB_SENHA".into()]);
        assert!(bloco.contains(&format!("[inserir-configuracao] T: `.memoria/tasks/{id}/scripts/inserir-configuracao.sh`")) && bloco.contains("com tela=ruim") && !bloco.contains("s3nh4"), "{bloco}");
        t = v.task;
        escrever(&mut t, "if then", "OUTRA_VARIAVEL");
        assert_eq!(t.scripts.len(), 1);
        assert!(!t.scripts[0].problema.is_empty() && !t.scripts[0].simula && t.scripts[0].ultima.is_none());
        assert!(rodar("x", false).unwrap_err().to_string().contains("OUTRA_VARIAVEL"));
        assert!(rodar("x", true).unwrap_err().to_string().contains("não sabe simular"));

        // Fora da Concluída não roda; apagar leva o arquivo.
        assert!(apagar_script(&p.0, &id, "inserir-configuracao").unwrap().task.scripts.is_empty());
        assert!(!armazem::pasta_task(&p.0, &id).unwrap().join("scripts/inserir-configuracao.sh").exists());
        t.etapa = Etapa::Qa;
        armazem::gravar_task(&p.0, &t).unwrap();
        assert!(rodar("x", false).unwrap_err().to_string().contains("Concluída"));
    }

    /// O Roteirista escreve um insert de verdade, e o app simula e roda num SQLite.
    /// `cargo test -- --ignored --nocapture roteirista_escreve_script_de_verdade`
    #[test]
    #[ignore]
    fn roteirista_escreve_script_de_verdade() {
        let p = ProjetoTeste::novo("roteirista");
        std::fs::write(p.0.join("esquema.sql"), "CREATE TABLE tela_config (\n  id INTEGER PRIMARY KEY,\n  tela TEXT NOT NULL UNIQUE,\n  titulo TEXT NOT NULL,\n  itens_por_pagina INTEGER NOT NULL DEFAULT 20\n);\n").unwrap();
        std::fs::write(p.0.join("banco.py"), "import os, sqlite3\n\ndef conectar():\n    return sqlite3.connect(os.environ['DB_ARQUIVO'])\n").unwrap();
        let python = if cfg!(windows) { "py" } else { "python3" };
        let sql = |codigo: &str| {
            let s = std::process::Command::new(python).args(["-c", &format!("import sqlite3;c=sqlite3.connect('loja.db');{codigo}")]).env("PYTHONIOENCODING", "utf-8").current_dir(&p.0).output().unwrap();
            assert!(s.status.success(), "{}", String::from_utf8_lossy(&s.stderr));
            String::from_utf8_lossy(&s.stdout).trim().to_string()
        };
        sql("c.executescript(open('esquema.sql').read())");
        ambiente::gravar(&p.0, None, "DB_ARQUIVO=loja.db\n").unwrap();
        let mut config = armazem::ler_config(&p.0);
        config.equipe.insert(Papel::Roteirista, crate::modelo::ConfigAgente { modelo: "haiku".into(), ..Default::default() });
        armazem::gravar_config(&p.0, &config).unwrap();
        let id = task_concluida(&p, "Tela de clientes").id;

        let pedido = "Script em Python que insere a configuração de uma tela em tela_config. Quero escolher a tela, o título e os itens por página.";
        let v = executar(&p.0, &p.0, &id, Acao::Scripts, pedido, |_| {}, || false, |l| println!("  {l}")).expect("o Roteirista deveria responder");
        let s = v.task.scripts[0].clone();
        println!("{s:#?}\n{}\ncusto: US$ {:.4}", std::fs::read_to_string(armazem::pasta_task(&p.0, &id).unwrap().join("scripts").join(&s.arquivo)).unwrap(), v.custo_usd);
        assert!(s.problema.is_empty() && s.simula && s.argumentos.len() == 3 && s.variaveis == ["DB_ARQUIVO"]);

        // Preenche pelo que o argumento parece ser: o nome é escolha do agente.
        let valores: BTreeMap<String, String> = s.argumentos.iter().map(|a| (a.nome.clone(), if a.tipo == crate::modelo::TipoArgumento::Numero { "50" } else if a.nome.contains("tit") { "Relação d'água" } else { "clientes" }.to_string())).collect();
        let rodar = |simular| rodar_script(&p.0, &id, &s.nome, &valores, simular, |_| {}, || false, |_| {}).unwrap().task.scripts[0].ultima.clone().unwrap();
        let contar = "print(c.execute('select tela, titulo, itens_por_pagina from tela_config').fetchall())";
        let u = rodar(true);
        println!("simulação: {}", u.saida);
        assert!(u.ok && u.saida.to_uppercase().contains("INSERT"));
        assert_eq!(sql(contar), "[]", "simular não insere");
        for _ in 0..2 {
            let u = rodar(false);
            println!("de verdade: {}", u.saida);
            assert!(u.ok);
            assert_eq!(sql(contar), "[('clientes', \"Relação d'água\", 50)]", "uma linha, mesmo rodando de novo");
        }
    }

    /// O Desenvolvedor muda o código de verdade, a execução é desfeita e refeita, e o
    /// Revisor aponta um defeito plantado, com o tipo do erro.
    /// `cargo test -- --ignored --nocapture desfaz_o_desenvolvedor_de_verdade`
    #[test]
    #[ignore]
    fn desfaz_o_desenvolvedor_de_verdade() {
        let p = ProjetoTeste::novo("desfaz-real");
        let git = |args: &[&str]| assert!(std::process::Command::new("git").args(["-c", "user.name=T", "-c", "user.email=t@exemplo.com"]).args(args).current_dir(&p.0).status().unwrap().success());
        let original = "export function frete(total) {\n  return total > 100 ? 0 : 15;\n}\n";
        std::fs::write(p.0.join("package.json"), "{\"name\":\"loja\",\"type\":\"module\"}").unwrap();
        std::fs::write(p.0.join("frete.js"), original).unwrap();
        git(&["init", "-q", "-b", "main"]);
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "1"]);
        let mut config = armazem::ler_config(&p.0);
        for papel in [Papel::Desenvolvedor, Papel::Revisor] {
            config.equipe.insert(papel, crate::modelo::ConfigAgente { modelo: "haiku".into(), ..Default::default() });
        }
        armazem::gravar_config(&p.0, &config).unwrap();
        let id = criar_task(&p.0, "Frete grátis").unwrap().task.id;
        definir_pequena(&p.0, &id, true).unwrap();
        salvar_spec(&p.0, &id, "# Frete grátis\n\n## Objetivo\nFrete grátis a partir de R$ 100, em frete.js. Crie também frete.test.js.\n\n## Critérios de aceite\n- CA-01: Dado um pedido de exatamente R$ 100, quando o frete é calculado, então ele é 0\n").unwrap();
        let na_etapa = |etapa| {
            let mut t = armazem::ler_task(&p.0, &id).unwrap();
            t.etapa = etapa;
            armazem::gravar_task(&p.0, &t).unwrap();
        };
        let ler = |f: &str| std::fs::read_to_string(p.0.join(f)).unwrap_or_default().replace("\r\n", "\n");

        na_etapa(Etapa::Implementar);
        let v = executar(&p.0, &p.0, &id, Acao::Implementar, "", |_| {}, || false, |l| println!("  {l}")).expect("o Desenvolvedor deveria responder");
        let feito = ler("frete.js");
        println!("{:#?}\n{feito}\ncusto: US$ {:.4}", v.voltar_atras, v.custo_usd);
        assert!(feito != original && v.task.implementacao.is_some());
        assert!(v.voltar_atras.unwrap().arquivos.contains(&"frete.js".to_string()));

        let v = desfazer_execucao(&p.0, &id, false).unwrap();
        assert_eq!((ler("frete.js").as_str(), v.task.implementacao.is_none(), v.diff_estatistica.trim()), (original, true, ""));
        let v = desfazer_execucao(&p.0, &id, true).unwrap();
        assert!(ler("frete.js") == feito && v.task.implementacao.is_some());

        // Um defeito que ninguém deixaria passar.
        std::fs::write(p.0.join("frete.js"), format!("{feito}\nexport function buscar(db, nome) {{\n  return db.query(\"SELECT * FROM pedidos WHERE nome = '\" + nome + \"'\");\n}}\n")).unwrap();
        na_etapa(Etapa::Revisar);
        let v = executar(&p.0, &p.0, &id, Acao::Revisar, "", |_| {}, || false, |l| println!("  {l}")).expect("o Revisor deveria responder");
        let achados = &v.task.revisoes[0].achados;
        println!("{achados:#?}\ncusto: US$ {:.4}", v.custo_usd);
        assert!(!achados.is_empty() && achados.iter().all(|a| !a.tipo.is_empty()));
    }

    /// O QA escreve os scripts de verdade: um critério que vale e um com defeito.
    /// `cargo test -- --ignored --nocapture qa_escreve_scripts_de_verdade`
    #[test]
    #[ignore]
    fn qa_escreve_scripts_de_verdade() {
        let p = ProjetoTeste::novo("scripts-reais");
        std::fs::write(p.0.join("package.json"), "{\"name\":\"loja\",\"type\":\"module\"}").unwrap();
        // O defeito: `>` em vez de `>=`.
        std::fs::write(p.0.join("frete.js"), "export function frete(total) {\n  return total > 100 ? 0 : 15;\n}\n").unwrap();
        let mut config = armazem::ler_config(&p.0);
        config.equipe.insert(Papel::Qa, crate::modelo::ConfigAgente { modelo: "haiku".into(), ..Default::default() });
        armazem::gravar_config(&p.0, &config).unwrap();
        let id = criar_task(&p.0, "Frete grátis").unwrap().task.id;
        salvar_spec(&p.0, &id, "# Frete grátis\n\n## Objetivo\nFrete grátis a partir de R$ 100.\n\n## Critérios de aceite\n- CA-01: Dado um pedido de R$ 99,99, quando o frete é calculado, então ele é 15\n- CA-02: Dado um pedido de exatamente R$ 100, quando o frete é calculado, então ele é 0\n").unwrap();
        let mut t = armazem::ler_task(&p.0, &id).unwrap();
        t.etapa = Etapa::Qa;
        armazem::gravar_task(&p.0, &t).unwrap();

        let v = executar(&p.0, &p.0, &id, Acao::Qa, "", |_| {}, || false, |l| println!("  {l}")).expect("o QA deveria responder");
        let r = &v.task.qa[0].resultados;
        println!("{r:#?}\ncusto: US$ {:.4}", v.custo_usd);
        for x in r {
            println!("--- {}\n{}", x.script, std::fs::read_to_string(armazem::pasta_task(&p.0, &id).unwrap().join("testes").join(&x.script)).unwrap_or_default());
        }
        assert!(r.iter().all(|x| !x.script.is_empty()), "todo critério com script");
        assert_eq!((r[0].status, r[1].status), (StatusCriterio::Passou, StatusCriterio::Falhou));

        // Corrige à mão: os mesmos scripts, sem IA, agora passam.
        std::fs::write(p.0.join("frete.js"), "export function frete(total) {\n  return total >= 100 ? 0 : 15;\n}\n").unwrap();
        let v = rodar_scripts_qa(&p.0, &id, "", |_| {}, || false, |_| {}).unwrap();
        assert!(v.gate.passou, "{:?}", v.gate.checagens);
    }

    /// QA com o projeto no ar e o navegador (Playwright MCP), com o Claude real.
    /// Na primeira vez, o npx baixa o @playwright/mcp.
    /// `cargo test -- --ignored --nocapture qa_com_navegador_de_verdade`
    #[test]
    #[ignore]
    fn qa_com_navegador_de_verdade() {
        testar_qa_com_navegador("navegador", crate::modelo::ConfigAgente { modelo: "haiku".into(), ..Default::default() });
    }

    /// O mesmo, com o Copilot CLI instalado e logado (usa a sua assinatura).
    /// `cargo test -- --ignored --nocapture qa_com_navegador_no_copilot`
    #[test]
    #[ignore]
    fn qa_com_navegador_no_copilot() {
        testar_qa_com_navegador("navegador-copilot", crate::modelo::ConfigAgente { ferramenta: crate::modelo::Ferramenta::CopilotCli, modelo: String::new(), ..Default::default() });
    }

    fn testar_qa_com_navegador(nome: &str, agente: crate::modelo::ConfigAgente) {
        let p = ProjetoTeste::novo(nome);
        std::fs::write(p.0.join("index.html"), "<!doctype html><html><head><title>Loja</title></head><body><h1>Loja Exemplo</h1><p>3 produtos</p></body></html>").unwrap();
        let porta = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let mut config = armazem::ler_config(&p.0);
        config.equipe.insert(Papel::Qa, agente);
        config.qa_rodando = crate::modelo::QaRodando {
            comando: format!("python -m http.server {porta} --bind 127.0.0.1"),
            url: format!("http://127.0.0.1:{porta}/"),
            navegador: true,
            espera_segundos: 30,
            ..Default::default()
        };
        armazem::gravar_config(&p.0, &config).unwrap();
        let id = criar_task(&p.0, "Página inicial").unwrap().task.id;
        salvar_spec(&p.0, &id, "# Página inicial\n\n## Objetivo\nMostrar a loja.\n\n## Critérios de aceite\n- CA-01: Dado a página inicial, quando ela abre no navegador, então o título principal (h1) é \"Loja Exemplo\"\n").unwrap();
        let mut t = armazem::ler_task(&p.0, &id).unwrap();
        t.etapa = Etapa::Qa;
        armazem::gravar_task(&p.0, &t).unwrap();

        let mut linhas = Vec::new();
        let v = executar(&p.0, &p.0, &id, Acao::Qa, "", |_| {}, || false, |l| linhas.push(l)).expect("o QA deveria responder");
        println!("progresso: {linhas:#?}");
        println!("resultado: {:#?}", v.task.qa.last().map(|r| &r.resultados));
        println!("custo: US$ {:.4}", v.custo_usd);
        assert!(linhas.iter().any(|l| l.contains("Projeto no ar")));
        assert!(linhas.iter().any(|l| l.contains("playwright")), "o QA deveria ter usado o navegador");
        assert_eq!(v.task.qa.last().unwrap().resultados[0].status, StatusCriterio::Passou);
        // O projeto saiu do ar no fim.
        assert!(std::net::TcpStream::connect(("127.0.0.1", porta)).is_err(), "o servidor deveria ter sido derrubado");
    }
}

