//! Monta o que cada agente recebe: o prompt de sistema (regras + skill) e a
//! mensagem com o contexto da task.
//!
//! Economia de tokens começa aqui: cada ação leva só o que precisa. O Revisor
//! recebe o diff pronto (não precisa explorar o repositório); a correção recebe
//! só os itens a corrigir; ninguém recebe o histórico de conversas, porque não há
//! conversa: cada execução é independente.
//!
//! `acao.rs` diz o que se pode pedir; `pedidos.rs` tem a parte de cada ação; `blocos.rs`, os
//! trechos que mais de uma usa.

mod acao;
mod blocos;
mod pedidos;

use crate::equipe::{ESTUDO, REGRAS};
use crate::git::Diff;
use crate::modelo::{ConfigProjeto, Papel, Task};
use crate::spec::{self, Spec};

pub use acao::Acao;
pub use blocos::{bloco_interrompida, bloco_scripts, bloco_scripts_da_task};
use blocos::{bloco_anexos, bloco_intervencoes, bloco_respostas};

/// Tudo o que um prompt pode usar. `'a` = as referências vivem enquanto o
/// chamador mantiver os dados; nada é copiado para montar o contexto.
pub struct Contexto<'a> {
    pub task: &'a Task,
    pub spec_md: &'a str,
    pub spec: &'a Spec,
    pub config: &'a ConfigProjeto,
    /// Conteúdo de `.memoria/decisoes.md`.
    pub decisoes: &'a str,
    pub diff: Option<&'a Diff>,
    /// Texto livre que o dev digitou junto do pedido ("foque em segurança").
    pub instrucao: &'a str,
    /// Nomes das variáveis de ambiente da task (os valores nunca vêm para o prompt).
    pub variaveis: &'a [String],
    /// Caminhos dos dados de teste (`.memoria/dados/…`).
    pub dados: &'a [String],
    /// Caminhos dos anexos da task do Jira ou da issue (`.memoria/tasks/<id>/anexos/…`).
    pub anexos: &'a [String],
    /// O bloco "Projetos desta task" (vazio com um projeto só; veja multiprojeto/).
    pub projetos: &'a str,
    /// As regras de negócio mapeadas pelo Analista (uma por linha; vazio se não houver).
    pub regras_de_negocio: &'a str,
    /// O bloco "O projeto está rodando" do QA (vazio se o app não subiu o projeto).
    pub qa_rodando: &'a str,
    /// O bloco de scripts do QA (scripts_qa.rs) ou do Roteirista (scripts_da_task.rs);
    /// vazio para os outros.
    pub scripts: &'a str,
    /// Os tipos de erro que o Revisor já usou neste projeto (erros_repetidos.rs).
    pub tipos_de_erro: &'a [String],
}

/// As partes do prompt de sistema, na ordem de autoridade.
pub struct PartesDoSistema<'a> {
    /// A Constituição do projeto (F e A): acima de tudo.
    pub constituicao: &'a str,
    /// Os artigos próprios do agente (DEV1, QA1…).
    pub do_agente: &'a str,
    /// A skill do papel (padrão ou personalizada no projeto).
    pub skill: &'a str,
    /// Os conceitos da biblioteca que ele aplica.
    pub conceitos: &'a str,
}

/// Prompt de sistema: Constituição → do agente → regras comuns → skill → conceitos.
/// Partes vazias ficam de fora.
pub fn sistema(p: &PartesDoSistema) -> String {
    // No fim: em que idioma responder (vazio em português).
    let idioma = crate::i18n::linha_do_prompt();
    let regras = [REGRAS.trim(), ESTUDO.trim()].join("\n");
    [p.constituicao, p.do_agente, regras.as_str(), p.skill, p.conceitos, idioma.as_str()]
        .iter()
        .map(|parte| parte.trim())
        .filter(|parte| !parte.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// A mensagem com o contexto da task para a ação.
pub fn mensagem(acao: Acao, ctx: &Contexto) -> String {
    let mut m = String::new();
    let comando = if ctx.config.comando_teste.trim().is_empty() { "nenhum configurado" } else { ctx.config.comando_teste.as_str() };

    m.push_str(&format!("# Task {}: {}\n\n", ctx.task.id, ctx.task.titulo));
    m.push_str(&format!("Comando de teste do projeto: `{comando}`\n\n"));
    let checagens: Vec<String> = ctx.config.checagens.iter().filter(|c| !c.comando.trim().is_empty()).map(|c| format!("`{}`", c.comando.trim())).collect();
    if !checagens.is_empty() && acao.papel() == Papel::Desenvolvedor {
        m.push_str(&format!("O app também roda, e todas têm que passar: {}\n\n", checagens.join(", ")));
    }
    m.push_str("## Spec (spec.md)\n\n");
    m.push_str(&spec::para_o_prompt(ctx.spec_md));
    m.push_str("\n\n");
    m.push_str(ctx.projetos);
    bloco_respostas(&mut m, ctx.task);
    bloco_intervencoes(&mut m, ctx.task);
    if usa_anexos(acao) {
        bloco_anexos(&mut m, ctx.anexos);
    }

    match acao {
        Acao::Perguntar => pedidos::perguntar(&mut m, ctx),
        Acao::Especificar => pedidos::especificar(&mut m, ctx),
        Acao::Planejar => pedidos::planejar(&mut m, ctx),
        Acao::Atualizar => pedidos::atualizar(&mut m, ctx),
        Acao::Implementar => pedidos::implementar(&mut m, ctx),
        Acao::CorrigirVerificacao => pedidos::corrigir_verificacao(&mut m, ctx),
        Acao::CorrigirRevisao => pedidos::corrigir_revisao(&mut m, ctx),
        Acao::CorrigirQa => pedidos::corrigir_qa(&mut m, ctx),
        Acao::Revisar => pedidos::revisar(&mut m, ctx),
        Acao::Qa | Acao::RetestarQa => pedidos::testar(&mut m, ctx, acao == Acao::RetestarQa),
        Acao::Memoria => pedidos::memoria(&mut m, ctx),
        Acao::Scripts => pedidos::scripts(&mut m, ctx),
    }

    if let Some(i) = ctx.task.interrompida.as_ref().filter(|i| i.acao == acao.id()) {
        m.push('\n');
        m.push_str(&bloco_interrompida(i));
    }
    if !ctx.instrucao.trim().is_empty() {
        m.push_str(&format!("\n## Pedido do dev\n\n{}\n", ctx.instrucao.trim()));
    }
    m
}

/// Quem precisa entender o pedido lê os anexos; quem corrige um item ou arquiva a task, não.
fn usa_anexos(acao: Acao) -> bool {
    matches!(acao, Acao::Perguntar | Acao::Especificar | Acao::Planejar | Acao::Atualizar | Acao::Implementar | Acao::Qa | Acao::RetestarQa | Acao::CorrigirQa)
}

#[cfg(test)]
mod testes {
    use super::blocos::bloco_decisoes;
    use super::*;
    use crate::modelo::{Achado, DecisaoAchado, Etapa, Revisao, Severidade, SituacaoPergunta};

    #[test]
    fn correcao_de_revisao_leva_so_os_aceitos() {
        let mut task = Task { id: "001-a".into(), titulo: "A".into(), ..Default::default() };
        let achado = |id: &str, decisao| Achado {
            id: id.into(),
            severidade: Severidade::Importante,
            arquivo: "a.rs".into(),
            linha: Some(3),
            problema: format!("problema {id}"),
            cenario: "c".into(),
            sugestao: "s".into(),
            regra: String::new(),
            tipo: String::new(),
            licao: String::new(),
            decisao,
            motivo_descarte: String::new(),
            orientacao: String::new(),
        };
        task.revisoes.push(Revisao {
            rodada: 1,
            em: "x".into(),
            nota: 6.0,
            resumo: String::new(),
            achados: vec![achado("R1-01", DecisaoAchado::Aceito), achado("R1-02", DecisaoAchado::Descartado)],
        });
        let s = spec::analisar("");
        let config = ConfigProjeto::default();
        let ctx = Contexto { task: &task, spec_md: "", spec: &s, config: &config, decisoes: "", diff: None, instrucao: "", variaveis: &[], dados: &[], anexos: &[], projetos: "", regras_de_negocio: "", qa_rodando: "", scripts: "", tipos_de_erro: &[] };
        let m = mensagem(Acao::CorrigirRevisao, &ctx);
        assert!(m.contains("problema R1-01"));
        assert!(m.contains("a.rs:3"));
        assert!(!m.contains("problema R1-02"));
    }

    #[test]
    fn respostas_vao_para_o_prompt_de_todos_e_as_abertas_nao_se_repetem() {
        let mut task = Task { id: "001-a".into(), titulo: "A".into(), ..Default::default() };
        for q in ["Quem aprova?", "Guarda o histórico?", "E no app?"] {
            task.nova_pergunta(Papel::Entrevistador, q, "", vec![]);
        }
        task.perguntas[0].situacao = SituacaoPergunta::Respondida;
        task.perguntas[0].resposta = "Só o admin".into();
        task.perguntas[0].respondida_em = Some("2026-01-01T10:00:00-03:00".into());
        task.perguntas[1].situacao = SituacaoPergunta::Delegada;
        let s = spec::analisar("");
        let config = ConfigProjeto::default();
        let ctx = Contexto { task: &task, spec_md: "", spec: &s, config: &config, decisoes: "", diff: None, instrucao: "", variaveis: &[], dados: &[], anexos: &[], projetos: "", regras_de_negocio: "", qa_rodando: "", scripts: "", tipos_de_erro: &[] };
        for acao in [Acao::Perguntar, Acao::Especificar, Acao::Planejar, Acao::Implementar, Acao::Revisar, Acao::Qa] {
            let m = mensagem(acao, &ctx);
            assert!(m.contains("[Q1] (nova: ajuste o que ela muda no que já foi feito) Quem aprova? → Só o admin"), "{acao:?}: {m}");
            assert!(m.contains("Guarda o histórico? → o dev deixou a escolha com você"), "{acao:?}");
            assert!(m.contains("- [Q3] E no app?\n"), "{acao:?}");
        }
    }

    #[test]
    fn decisoes_sem_entradas_nao_entram() {
        let mut m = String::new();
        bloco_decisoes(&mut m, "# Decisões\n\nExplicação do arquivo.\n");
        assert!(m.is_empty());
        bloco_decisoes(&mut m, "# Decisões\n\n## 2026-01-01 · Usar SQLite\n- motivo\n");
        assert!(m.contains("Usar SQLite"));
    }

    #[test]
    fn qa_recebe_so_os_nomes_das_variaveis() {
        let task = Task { id: "001-a".into(), titulo: "A".into(), ..Default::default() };
        let s = spec::analisar("## Critérios de aceite\n- CA-01: Dado x, então y\n");
        let config = ConfigProjeto::default();
        let nomes = vec!["BASE_URL".to_string(), "SENHA_QA".to_string()];
        let dados = vec![".memoria/dados/pedido.json".to_string()];
        let ctx = Contexto { task: &task, spec_md: "", spec: &s, config: &config, decisoes: "", diff: None, instrucao: "", variaveis: &nomes, dados: &dados, anexos: &[], projetos: "", regras_de_negocio: "", qa_rodando: "", scripts: "", tipos_de_erro: &[] };
        let m = mensagem(Acao::Qa, &ctx);
        assert!(m.contains("`$SENHA_QA`"));
        assert!(m.contains(".memoria/dados/pedido.json"));
        // O Especificador não precisa de ambiente.
        assert!(!mensagem(Acao::Especificar, &ctx).contains("Ambiente de teste"));
    }

    #[test]
    fn os_anexos_vao_como_lista_para_quem_precisa_deles() {
        let task = Task { id: "001-a".into(), titulo: "A".into(), ..Default::default() };
        let s = spec::analisar("");
        let config = ConfigProjeto::default();
        let anexos = vec![".memoria/tasks/001-a/anexos/tela.png".to_string()];
        let ctx = Contexto { task: &task, spec_md: "", spec: &s, config: &config, decisoes: "", diff: None, instrucao: "", variaveis: &[], dados: &[], anexos: &anexos, projetos: "", regras_de_negocio: "", qa_rodando: "", scripts: "", tipos_de_erro: &[] };
        assert!(mensagem(Acao::Especificar, &ctx).contains("- `.memoria/tasks/001-a/anexos/tela.png`\n"));
        assert!(!mensagem(Acao::CorrigirRevisao, &ctx).contains("tela.png"));
        assert!(!mensagem(Acao::Especificar, &Contexto { anexos: &[], ..ctx }).contains("Anexos"));
    }

    #[test]
    fn sistema_segue_a_ordem_e_pula_vazios() {
        let t = sistema(&PartesDoSistema { constituicao: "CONST", do_agente: "", skill: "SKILL", conceitos: "CONCEITOS" });
        let (c, s, k) = (t.find("CONST").unwrap(), t.find("SKILL").unwrap(), t.find("CONCEITOS").unwrap());
        assert!(c < s && s < k);
        assert!(!t.contains("\n\n\n\n"), "parte vazia não deixa buraco");
    }

    #[test]
    fn memoria_so_na_etapa_concluida() {
        assert_eq!(Acao::Memoria.etapa(), Etapa::Concluida);
        // Os testes do projeto podem quebrar numa correção em Revisar ou no QA.
        assert!([Etapa::Implementar, Etapa::Revisar, Etapa::Qa].into_iter().all(|e| Acao::CorrigirVerificacao.vale_em(e)));
        assert!(!Acao::CorrigirVerificacao.vale_em(Etapa::Concluida) && !Acao::Implementar.vale_em(Etapa::Revisar) && Acao::Qa.vale_em(Etapa::Qa));
        assert_eq!(Acao::CorrigirQa.papel(), Papel::Desenvolvedor);
        assert_eq!((Acao::Perguntar.papel(), Acao::Perguntar.etapa()), (Papel::Entrevistador, Etapa::Especificar));
    }
}
