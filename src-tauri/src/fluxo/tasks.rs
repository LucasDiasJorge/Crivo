//! Criar uma task e mudar o que é dela: a spec, o tipo, as tags e os projetos.

use std::path::{Path, PathBuf};

use super::{gravar, visao, VisaoTask};
use crate::erro::Resultado;
use crate::integracoes::{anexos, ItemExterno};
use crate::modelo::{agora, Etapa, ProjetoDaTask, Task, TipoDaTask, VinculoExterno};
use crate::spec::{self, CriterioEmCampos};
use crate::{ambiente, anexos_da_task, armazem, regra, tags, workspace};

const MODELO_SPEC: &str = include_str!("../../modelos/spec.md");

const MODELO_SPEC_PEQUENA: &str = include_str!("../../modelos/spec-pequena.md");

pub fn criar_task(projeto: &Path, titulo: &str) -> Resultado<VisaoTask> {
    let task = nova_task(projeto, titulo)?;
    armazem::gravar_spec(projeto, &task.id, &modelo_da_spec(&task))?;
    gravar(projeto, task)
}

/// Uma task ainda só na memória: quem chama grava a spec e ela.
pub(super) fn nova_task(projeto: &Path, titulo: &str) -> Resultado<Task> {
    let titulo = titulo.trim();
    if titulo.is_empty() {
        return Err(regra!("Dê um título à task."));
    }
    if !armazem::pasta_memoria(projeto).is_dir() {
        return Err(regra!("Prepare o projeto antes de criar tasks."));
    }
    let id = format!("{:03}-{}", armazem::proximo_numero(projeto), armazem::slug(titulo));
    let mut task = Task { id, titulo: titulo.to_string(), criada_em: agora(), ..Default::default() };
    task.registrar("Task criada.");
    // Task de workspace: começa com todos os projetos dele (dá para tirar na task).
    if let Some(w) = workspace::ler(projeto) {
        task.projetos = w.projetos.into_iter().filter(|p| Path::new(&p.pasta).is_dir()).collect();
    }
    Ok(task)
}

/// Cria uma task a partir de uma task do Jira ou de uma issue do GitHub: o
/// título vem com a chave, e a descrição vai para o Contexto da spec.
pub fn criar_task_de_item(projeto: &Path, item: &ItemExterno) -> Resultado<VisaoTask> {
    if let Some(t) = armazem::listar_tasks(projeto).into_iter().find(|t| t.origem.as_ref().is_some_and(|o| o.chave == item.chave)) {
        return Err(regra!("{} já virou a task {}.", item.chave, t.id));
    }
    let mut task = nova_task(projeto, &format!("{} · {}", item.chave, item.titulo))?;
    // A descrição entra no Contexto (cortada: specs longas custam token em toda execução).
    let descricao: String = item.descricao.chars().take(6000).collect();
    let contexto = format!("Origem: [{}]({}) · {} · {}\n\n{}", item.chave, item.url, item.tipo, item.estado, descricao.trim());
    armazem::gravar_spec(projeto, &task.id, &spec::substituir_secao(&modelo_da_spec(&task), "Contexto", &contexto))?;
    task.origem = Some(VinculoExterno { origem: item.origem, chave: item.chave.clone(), url: item.url.clone() });
    task.tags = tags::arrumar(projeto, &item.etiquetas);
    task.registrar(format!("Criada a partir de {} ({}).", item.chave, item.url));
    gravar(projeto, task)
}

/// Baixa os anexos da task do Jira ou da issue de onde esta nasceu.
pub fn carregar_anexos(dir_app: &Path, projeto: &Path, id: &str) -> Resultado<VisaoTask> {
    let origem = armazem::ler_task(projeto, id)?.origem.ok_or_else(|| regra!("Esta task não veio do Jira nem do GitHub."))?;
    anexos_da_task::guardar(projeto, id, anexos::listar(dir_app, &origem)?, anexos::baixar)?;
    // Relê: a task pode ter andado enquanto os arquivos baixavam.
    visao(projeto, armazem::ler_task(projeto, id)?)
}

/// A spec em branco do tamanho da task.
pub(super) fn modelo_da_spec(task: &Task) -> String {
    let base = if task.pequena { MODELO_SPEC_PEQUENA } else { MODELO_SPEC };
    // As seções do tipo vêm antes dos critérios, que são tirados delas.
    let antes_dos_criterios = format!("{}## Critérios de aceite", task.tipo.secoes());
    base.replacen("## Critérios de aceite", &antes_dos_criterios, 1).replace("{{titulo}}", &task.titulo)
}

/// Muda o tipo da task. Com a spec ainda em branco, o modelo acompanha; com texto seu,
/// ela fica como está, e é o Especificador que passa a cobrar as seções do tipo.
pub fn definir_tipo(projeto: &Path, id: &str, tipo: TipoDaTask) -> Resultado<VisaoTask> {
    let task = armazem::ler_task(projeto, id)?;
    if task.etapa != Etapa::Especificar {
        return Err(regra!("O tipo da task só muda em Especificar: volte para lá."));
    }
    if task.tipo == tipo {
        return visao(projeto, task);
    }
    trocar_modelo(projeto, task, format!("Tipo da task: {}.", tipo.nome()), |t| t.tipo = tipo)
}

/// Marca (ou desmarca) a task como pequena: spec curta e sem a etapa Planejar.
/// Só no começo, porque depois a etapa que ela pula já passou (ou já faz falta).
pub fn definir_pequena(projeto: &Path, id: &str, pequena: bool) -> Resultado<VisaoTask> {
    let task = armazem::ler_task(projeto, id)?;
    if task.etapa != Etapa::Especificar {
        return Err(regra!("O tamanho da task só muda em Especificar: volte para lá."));
    }
    if task.pequena == pequena {
        return visao(projeto, task);
    }
    let frase = if pequena { "Task pequena: sem a etapa Planejar." } else { "Voltou a ser uma task completa, com a etapa Planejar." };
    trocar_modelo(projeto, task, frase.into(), |t| t.pequena = pequena)
}

/// Com a spec ainda em branco, o modelo acompanha a mudança; o que você escreveu fica.
fn trocar_modelo(projeto: &Path, mut task: Task, frase: String, mudar: impl FnOnce(&mut Task)) -> Resultado<VisaoTask> {
    let em_branco = armazem::ler_spec(projeto, &task.id)?.trim() == modelo_da_spec(&task).trim();
    mudar(&mut task);
    task.registrar(frase);
    if em_branco {
        armazem::gravar_spec(projeto, &task.id, &modelo_da_spec(&task))?;
    }
    gravar(projeto, task)
}

/// Troca as tags da task. São suas, para achar e filtrar: não vão para os agentes.
pub fn definir_tags(projeto: &Path, id: &str, novas: &[String]) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    task.tags = tags::arrumar(projeto, novas);
    gravar(projeto, task)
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

/// Grava um critério escrito em campos. `texto`: a spec como está no editor, para o que
/// você ainda não salvou não se perder. `criterio_id` vazio = um critério novo.
pub fn gravar_criterio(projeto: &Path, id: &str, texto: &str, criterio_id: &str, campos: &CriterioEmCampos) -> Resultado<VisaoTask> {
    if [&campos.dado, &campos.quando, &campos.entao].iter().any(|c| c.trim().is_empty()) {
        return Err(regra!("Preencha os três campos: dado, quando e então."));
    }
    let (nova, _) = spec::gravar_criterio(texto, criterio_id, campos);
    salvar_spec(projeto, id, &nova)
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
    gravar(projeto, task)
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

#[cfg(test)]
mod testes {
    use crate::fluxo::apoio::*;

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
            origem: OrigemExterna::Github, chave: "#42".into(), titulo: "Bug".into(), estado: "open".into(), tipo: "issue".into(), responsavel: String::new(),
            etiquetas: texto(&["bug", "front-end"]), atualizado_em: String::new(), url: "u".into(), descricao: String::new(),
        };
        assert_eq!(criar_task_de_item(&p.0, &item).unwrap().task.tags, ["bug", "Front-end"]);

        // Tirar é mandar a lista sem ela.
        assert!(definir_tags(&p.0, &a, &[]).unwrap().task.tags.is_empty());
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
        assert_eq!(tasks, [outra.as_str()]);
        assert_eq!(std::fs::read_dir(armazem::pasta_tasks(&p.0)).unwrap().count(), 1, "nada fica para trás");
        assert!(!ambiente::arquivo(&p.0, Some(&id)).unwrap().exists());
        assert!(ambiente::arquivo(&p.0, None).unwrap().exists() && ambiente::arquivo(&p.0, Some(&outra)).unwrap().exists());
        // Um id que não é de task nunca chega a apagar nada.
        assert!(apagar_task(&p.0, "../..").is_err() && apagar_task(&p.0, &id).is_err());
        assert!(armazem::arquivo_config(&p.0).is_file());
    }
}
