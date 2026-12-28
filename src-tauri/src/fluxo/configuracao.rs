//! O que vale para o projeto inteiro: Constituição, ambiente, equipe e o prompt de cada agente.

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::ambiente::{self, ArquivoDado, Variavel};
use crate::anexos::{self, Anexo};
use crate::equipe::{self, VisaoAgente};
use crate::erro::Resultado;
use crate::erros_repetidos::{self, ErroRepetido};
use crate::modelo::{ConfigProjeto, Papel};
use crate::projeto::MODELO_CONSTITUICAO;
use crate::prompts::{self, PartesDoSistema};
use crate::{armazem, biblioteca, constituicao, regra, spec, tentativas, workspace};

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
    armazem::exigir_preparado(projeto)?;
    armazem::gravar(&armazem::arquivo_constituicao(projeto), texto)?;
    Ok(ler_constituicao(projeto))
}

/// O que fazer com um erro que se repete: com `artigo`, ele entra na Constituição;
/// vazio, não é uma regra. Nos dois casos, não é sugerido de novo.
pub fn decidir_erro_repetido(projeto: &Path, tipo: &str, artigo: &str) -> Resultado<VisaoConstituicao> {
    armazem::exigir_preparado(projeto)?;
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
    armazem::exigir_preparado(projeto)?;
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
    armazem::exigir_preparado(projeto)?;
    ambiente::gravar(projeto, task_id, texto)?;
    ler_ambiente(projeto, task_id)
}

/// Cria (se faltar) e devolve a pasta de dados de teste, para abrir no Explorer.
pub fn pasta_dados(projeto: &Path, task_id: Option<&str>) -> Resultado<PathBuf> {
    let pasta = ambiente::pasta_dados(projeto, task_id)?;
    std::fs::create_dir_all(&pasta)?;
    Ok(pasta)
}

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

/// O prompt de sistema de um agente (tela Agente e toda execução dele): Constituição do
/// projeto, a dele, regras comuns, skill e conceitos.
pub fn previa_prompt(projeto: &Path, dir_app: &Path, papel: Papel) -> PromptMontado {
    montar_sistema(projeto, dir_app, papel, &armazem::ler_config(projeto))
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
    let constituicao = constituicao::texto_para_prompt(&constituicao::do_projeto(projeto), &workspace::constituicoes_do_projeto(projeto), &anexos::bloco_para_prompt(&lista));
    let do_agente = equipe::texto_do_agente(perfil, &ajustes.artigos);
    let skill = armazem::ler_skill_personalizada(projeto, perfil.skill).unwrap_or_else(|| perfil.skill_padrao.to_string());
    let (conceitos, conceitos_faltando) = biblioteca::buscar(dir_app, &ajustes.conceitos);
    let conceitos = biblioteca::texto_para_prompt(&conceitos);

    let texto = prompts::sistema(&PartesDoSistema { constituicao: &constituicao, do_agente: &do_agente, skill: &skill, conceitos: &conceitos });
    let regras = [equipe::REGRAS, equipe::ESTUDO].concat();
    let partes = [
        ("Constituição do projeto", constituicao.as_str()),
        ("Constituição do agente", do_agente.as_str()),
        ("Regras comuns", regras.as_str()),
        ("Skill", skill.as_str()),
        ("Conceitos", conceitos.as_str()),
    ]
    .into_iter()
    .filter(|(_, t)| !t.trim().is_empty())
    .map(|(nome, t)| ParteDoPrompt { nome: nome.into(), tokens: biblioteca::estimar_tokens(t) })
    .collect();
    PromptMontado { tokens: biblioteca::estimar_tokens(&texto), texto, partes, conceitos_faltando }
}

#[cfg(test)]
mod testes {
    use crate::fluxo::apoio::*;

    #[test]
    fn erro_repetido_vira_artigo_no_fim_da_secao_e_nao_volta() {
        let p = ProjetoTeste::novo("repetido");
        std::fs::remove_file(armazem::arquivo_constituicao(&p.0)).unwrap(); // vale também sem o arquivo
        for n in 1..=3 {
            let id = criar_task(&p.0, &format!("T{n}")).unwrap().task.id;
            let mut task = p.task(&id);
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

    #[test]
    fn pacote_inicial_chega_ao_prompt_dos_agentes() {
        let p = ProjetoTeste::novo("pacote");
        let dir_app = p.0.join("app");
        let v = biblioteca::adicionar_pacote(&dir_app, Some(&p.0)).unwrap();
        for item in &v.pacote {
            let previa = previa_prompt(&p.0, &dir_app, item.papel);
            assert!(previa.conceitos_faltando.is_empty(), "{}", item.nome);
            assert!(previa.partes.iter().any(|x| x.nome == "Conceitos"), "{}", item.nome);
        }
        let solto = p.0.join("sem-preparar");
        std::fs::create_dir_all(&solto).unwrap();
        assert!(biblioteca::adicionar_pacote(&dir_app, Some(&solto)).is_err());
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
            ConfigAgente { artigos: vec!["Nunca use unwrap fora dos testes.".into()], conceitos: vec!["tdd".into(), "sumiu".into()], ..Default::default() },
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
    fn projeto_cumpre_a_constituicao_do_workspace() {
        let p = ProjetoTeste::novo("ws-membro");
        let git_teste = |args: &[&str]| std::process::Command::new("git").args(args).current_dir(&p.0).output().expect("git instalado");
        git_teste(&["init", "-q"]);
        std::fs::create_dir_all(p.0.join("infra")).unwrap();
        std::fs::write(p.0.join("infra/main.tf"), "x").unwrap();
        let w = WorkspaceTeste::novo("Regras", &[&p.0]);
        armazem::gravar(&armazem::arquivo_constituicao(&w.0), "## Artigos\n- Toda rota tem versão.\n\n## Arquivos protegidos\n- infra/**\n").unwrap();

        let id = criar_task(&p.0, "X").unwrap().task.id;
        let mut t = p.task(&id);
        assert!(t.projetos.is_empty(), "a task continua só do projeto");
        t.etapa = Etapa::Implementar;
        armazem::gravar_task(&p.0, &t).unwrap();
        let gate = abrir_task(&p.0, &id).unwrap().gate;
        assert!(gate.checagens.iter().any(|c| !c.ok && c.detalhe.contains("infra/main.tf")), "{:?}", gate.checagens);
        let prompt = previa_prompt(&p.0, &p.0, Papel::Planejador).texto;
        assert!(prompt.contains("Toda rota tem versão. (workspace Regras)") && prompt.contains("`infra/**`"));
    }
}
