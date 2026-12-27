//! Monta o que cada agente recebe: o prompt de sistema (regras + skill) e a
//! mensagem com o contexto da task.
//!
//! Economia de tokens começa aqui: cada ação leva só o que precisa. O Revisor
//! recebe o diff pronto (não precisa explorar o repositório); a correção recebe
//! só os itens a corrigir; ninguém recebe o histórico de conversas, porque não há
//! conversa: cada execução é independente.

use serde::{Deserialize, Serialize};

use crate::equipe::REGRAS;
use crate::fluxo::faltam_no_qa;
use crate::git::Diff;
use crate::modelo::{
    ConfigProjeto, DecisaoAchado, Etapa, Interrompida, Papel, Pergunta, Proposta, Reject, ResultadoCriterio, SituacaoPergunta, StatusCriterio, Task, TipoDaTask,
};
use crate::scripts;
use crate::scripts_da_task;
use crate::scripts_qa;
use crate::spec::{self, Spec};

/// O que o dev pediu para um agente fazer. Cada ação pertence a uma etapa
/// e é feita por um papel.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Acao {
    /// Perguntar sobre o escopo antes de escrever a spec.
    Perguntar,
    Especificar,
    Planejar,
    Implementar,
    CorrigirVerificacao,
    Revisar,
    CorrigirRevisao,
    Qa,
    /// Testa de novo só os critérios que ainda precisam de correção.
    RetestarQa,
    CorrigirQa,
    Memoria,
    /// Escreve os scripts que você pediu (scripts_da_task.rs).
    Scripts,
}

impl Acao {
    /// Quem faz.
    pub fn papel(self) -> Papel {
        match self {
            Acao::Perguntar => Papel::Entrevistador,
            Acao::Especificar => Papel::Especificador,
            Acao::Planejar => Papel::Planejador,
            Acao::Implementar | Acao::CorrigirVerificacao | Acao::CorrigirRevisao | Acao::CorrigirQa => Papel::Desenvolvedor,
            Acao::Revisar => Papel::Revisor,
            Acao::Qa | Acao::RetestarQa => Papel::Qa,
            Acao::Memoria => Papel::Arquivista,
            Acao::Scripts => Papel::Roteirista,
        }
    }

    /// Em que etapa a ação é permitida. A memória e os scripts só no fim (pedido do dev).
    pub fn etapa(self) -> Etapa {
        match self {
            Acao::Perguntar | Acao::Especificar => Etapa::Especificar,
            Acao::Planejar => Etapa::Planejar,
            Acao::Implementar | Acao::CorrigirVerificacao => Etapa::Implementar,
            Acao::Revisar | Acao::CorrigirRevisao => Etapa::Revisar,
            Acao::Qa | Acao::RetestarQa | Acao::CorrigirQa => Etapa::Qa,
            Acao::Memoria | Acao::Scripts => Etapa::Concluida,
        }
    }

    /// A ação pode rodar nesta etapa? Os testes do projeto podem falhar depois de uma
    /// correção em Revisar ou no QA: corrigir não obriga a voltar para Implementar.
    pub fn vale_em(self, etapa: Etapa) -> bool {
        etapa == self.etapa() || (self == Acao::CorrigirVerificacao && (Etapa::Implementar..=Etapa::Qa).contains(&etapa))
    }

    /// Identificador gravado no registro de execuções.
    pub fn id(self) -> &'static str {
        match self {
            Acao::Perguntar => "perguntar",
            Acao::Especificar => "especificar",
            Acao::Planejar => "planejar",
            Acao::Implementar => "implementar",
            Acao::CorrigirVerificacao => "corrigir_verificacao",
            Acao::Revisar => "revisar",
            Acao::CorrigirRevisao => "corrigir_revisao",
            Acao::Qa => "qa",
            Acao::RetestarQa => "retestar_qa",
            Acao::CorrigirQa => "corrigir_qa",
            Acao::Memoria => "memoria",
            Acao::Scripts => "scripts",
        }
    }

    /// O diff entra no prompt?
    pub fn precisa_diff(self) -> bool {
        matches!(self, Acao::Revisar | Acao::Memoria)
    }
}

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
    /// O bloco "Projetos desta task" (vazio com um projeto só; veja multiprojeto.rs).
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
    [p.constituicao, p.do_agente, REGRAS, p.skill, p.conceitos, idioma.as_str()]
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

    match acao {
        Acao::Perguntar => {
            bloco_decisoes(&mut m, ctx.decisoes);
            bloco_regras(&mut m, ctx.regras_de_negocio);
            m.push_str("## Pedido\n\nPergunte o que falta decidir no escopo desta task, seguindo a sua skill.\n");
        }
        Acao::Especificar => {
            bloco_decisoes(&mut m, ctx.decisoes);
            bloco_regras(&mut m, ctx.regras_de_negocio);
            if let Some(Proposta::Spec { texto, .. }) = &ctx.task.proposta {
                bloco_proposta(&mut m, texto);
            }
            m.push_str("## Pedido\n\nReescreva a spec seguindo a sua skill.\n");
            if ctx.task.tipo != TipoDaTask::Geral {
                let secoes: Vec<String> = ctx.task.tipo.secoes().lines().filter(|l| l.starts_with("## ")).map(|l| format!("`{l}`")).collect();
                m.push_str(&format!("\n{} Além das seções da sua skill, escreva estas, antes dos critérios: {}.\n", ctx.task.tipo.pedido(), secoes.join(", ")));
            }
            m.push_str("\nSe um critério só se prova de um jeito, diga qual logo depois do id: `- CA-01 [http]: …`. As marcas são `[comando]`, `[http]`, `[tela]` e `[playwright]`. Mantenha as que já existem.\n");
            if ctx.task.pequena {
                m.push_str("\nEsta é uma task pequena, um ajuste de poucas linhas. Vale acima da lista de seções da sua skill: escreva só `# <título>`, `## Objetivo` (uma ou duas frases) e `## Critérios de aceite` (um critério; no máximo três). Mantenha as outras seções só se já tiverem texto. Se o pedido não couber numa task pequena, diga isso em `mudancas`.\n");
            }
        }
        Acao::Planejar => {
            bloco_decisoes(&mut m, ctx.decisoes);
            bloco_regras(&mut m, ctx.regras_de_negocio);
            bloco_ambiente(&mut m, ctx, false);
            if let Some(Proposta::Plano { texto }) = &ctx.task.proposta {
                bloco_proposta(&mut m, texto);
            }
            m.push_str("## Pedido\n\nEscreva o plano de implementação.\n");
        }
        Acao::Implementar => {
            bloco_ambiente(&mut m, ctx, true);
            m.push_str(if ctx.task.pequena {
                "## Pedido\n\nImplemente a task conforme a spec. É uma task pequena, sem plano: faça a menor mudança que cumpre os critérios. Se o código mostrar que ela é maior do que isso, não amplie: faça a parte segura e diga o que falta em `pendencias`.\n"
            } else {
                "## Pedido\n\nImplemente a task conforme a spec e o plano.\n"
            });
        }
        Acao::CorrigirVerificacao => {
            bloco_ambiente(&mut m, ctx, true);
            m.push_str("## O que corrigir\n\n");
            match &ctx.task.verificacao {
                Some(v) => m.push_str(&format!(
                    "O comando `{}` falhou (código {:?}). Final da saída:\n\n```text\n{}\n```\n",
                    v.comando, v.codigo_saida, v.saida.trim()
                )),
                None => m.push_str("Rode o comando de teste e corrija o que falhar.\n"),
            }
        }
        Acao::CorrigirRevisao => {
            m.push_str("## O que corrigir (achados aceitos no code review)\n\n");
            if let Some(r) = ctx.task.revisoes.last() {
                for a in r.achados.iter().filter(|a| a.decisao == DecisaoAchado::Aceito) {
                    let onde = match a.linha {
                        Some(l) => format!("{}:{l}", a.arquivo),
                        None => a.arquivo.clone(),
                    };
                    m.push_str(&format!("- [{}] {onde}: {}\n  Cenário: {}\n  Sugestão: {}\n", a.id, a.problema, a.cenario, a.sugestao));
                    if !a.orientacao.trim().is_empty() {
                        m.push_str(&format!("  Orientação do dev (siga): {}\n", a.orientacao.trim()));
                    }
                }
            }
        }
        Acao::CorrigirQa => {
            bloco_ambiente(&mut m, ctx, true);
            m.push_str("## O que corrigir (critérios que não passaram no QA)\n\n");
            let mut rejeitado = false;
            if let Some(r) = ctx.task.qa.last() {
                // Só o que ainda precisa: o que você conferiu à mão ou adiou fica de fora.
                for res in r.resultados.iter().filter(|r| r.precisa_correcao()) {
                    m.push_str(&format!("- {}: {}\n  Como testou: {}\n  Evidência: {}\n  Obs.: {}\n", res.id, res.criterio, res.como, res.evidencia, res.observacao));
                    if !res.como_rodar.is_empty() {
                        m.push_str(&format!("  Para repetir: {}\n", res.como_rodar.replace('\n', " / ")));
                    }
                    for reject in ctx.task.rejects_abertos(&res.id) {
                        rejeitado = true;
                        // Até o QA do app testar de novo, o relato já é a evidência.
                        if !res.evidencia.contains(&reject.texto) {
                            m.push_str(&format!("  Reject do QA ({}): {}\n", reject.id, reject.texto));
                        }
                    }
                    if !res.script.is_empty() {
                        m.push_str(&format!("  Script que reprova: rode `{}` na pasta do projeto antes e depois da correção (não altere o script)\n", scripts::comando(&ctx.task.id, scripts_qa::PASTA, &res.script)));
                    }
                    if !res.orientacao.trim().is_empty() {
                        m.push_str(&format!("  Orientação do dev (siga): {}\n", res.orientacao.trim()));
                    }
                }
            }
            if rejeitado {
                m.push_str("\nOs casos com `RJ` vieram de uma pessoa do QA, que testou a entrega depois de tudo passar: os testes de hoje não pegam o erro. Em cada um, nesta ordem: reproduza o caso com os dados e os passos do relato; ache a causa antes de mudar o código; escreva um teste do projeto que falhe por causa dela; corrija a causa, e não o sintoma; veja se o mesmo erro existe em outro ponto do que a task mudou.\n");
            }
        }
        Acao::Revisar => {
            bloco_decisoes(&mut m, ctx.decisoes);
            bloco_regras(&mut m, ctx.regras_de_negocio);
            bloco_rodadas_anteriores(&mut m, ctx.task);
            if !ctx.tipos_de_erro.is_empty() {
                m.push_str(&format!("## Tipos de erro já usados neste projeto\n\nUse o mesmo nome em `tipo` quando a classe for a mesma: {}.\n\n", ctx.tipos_de_erro.iter().map(|t| format!("`{t}`")).collect::<Vec<_>>().join(", ")));
            }
            bloco_diff(&mut m, ctx.diff);
            m.push_str("## Pedido\n\nRevise o diff seguindo a sua skill.\n");
        }
        Acao::Qa | Acao::RetestarQa => {
            bloco_ambiente(&mut m, ctx, true);
            bloco_regras(&mut m, ctx.regras_de_negocio);
            m.push_str(ctx.qa_rodando);
            m.push_str(ctx.scripts);
            if let Some(i) = ctx.task.implementacao.as_ref().filter(|i| !i.arquivos_alterados.is_empty()) {
                let qual = if i.correcao { "última correção" } else { "implementação" };
                m.push_str(&format!("Arquivos que a {qual} mudou: {}\n\n", i.arquivos_alterados.join(", ")));
            }
            // No reteste, só os critérios que ainda precisam (os outros já têm prova) e os
            // que não entraram na rodada, porque você marcou só alguns.
            let precisam: Vec<&str> = match ctx.task.qa.last() {
                Some(r) if acao == Acao::RetestarQa => r.resultados.iter().filter(|x| x.precisa_correcao()).map(|x| x.id.as_str()).chain(faltam_no_qa(ctx.spec, r)).collect(),
                _ => Vec::new(),
            };
            m.push_str("## Critérios a testar\n\n");
            let entra = |id: &str| precisam.is_empty() || precisam.contains(&id);
            let mut provas: Vec<spec::Prova> = Vec::new();
            for k in ctx.spec.criterios.iter().filter(|k| entra(&k.id)) {
                let marca = if k.prova == spec::Prova::Livre { String::new() } else { format!(" [{}]", k.prova.marca()) };
                m.push_str(&format!("- {}{marca}: {}\n", k.id, k.texto));
                if k.prova != spec::Prova::Livre && !provas.contains(&k.prova) {
                    provas.push(k.prova);
                }
            }
            if !provas.is_empty() {
                m.push_str("\nA marca entre colchetes é a prova que o dev pediu para o critério. Se não der para fazer assim, use `nao_testado` e diga o que falta:\n");
                for p in provas {
                    m.push_str(&format!("- `[{}]`: {}\n", p.marca(), p.pedido()));
                }
            }
            // Os já resolvidos também: um script reescrito não pode deixar o caso voltar.
            let rejects: Vec<&Reject> = ctx.task.rejects.iter().filter(|r| entra(&r.criterio)).collect();
            if !rejects.is_empty() {
                m.push_str("\n## Rejects do QA do time\n\nUma pessoa testou a entrega e encontrou estes casos. O script do critério reproduz cada um, com os mesmos dados e passos, além do que ele já prova: só passa se o caso não acontecer mais.\n\n");
                for r in rejects {
                    m.push_str(&format!("- {} ({}): {}\n", r.id, r.criterio, r.texto));
                }
            }
            m.push_str("\n## Pedido\n\nTeste cada critério e devolva o script e a evidência de cada um.\n");
        }
        Acao::Memoria => {
            bloco_decisoes(&mut m, ctx.decisoes);
            if let Some(i) = &ctx.task.implementacao {
                m.push_str(&format!("## Relato do Desenvolvedor\n\n{}\n\n", i.resumo));
            }
            if let Some(r) = ctx.task.revisoes.last() {
                m.push_str(&format!("## Última revisão\n\nNota {:.1}. {}\n\n", r.nota, r.resumo));
            }
            if let Some(d) = ctx.diff {
                m.push_str(&format!("## Arquivos alterados\n\n```text\n{}\n```\n\n", d.estatistica.trim()));
            }
            m.push_str("## Pedido\n\nProponha o que vale registrar na memória do projeto.\n");
        }
        Acao::Scripts => {
            bloco_decisoes(&mut m, ctx.decisoes);
            bloco_regras(&mut m, ctx.regras_de_negocio);
            if let Some(i) = &ctx.task.implementacao {
                m.push_str(&format!("## Relato do Desenvolvedor\n\n{}\n\nArquivos alterados: {}\n\n", i.resumo, i.arquivos_alterados.join(", ")));
            }
            m.push_str(ctx.scripts);
            m.push_str("Escreva o script do pedido abaixo, seguindo a sua skill.\n");
        }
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

/// O que a execução anterior já tinha feito quando parou: a próxima continua dali.
pub fn bloco_interrompida(i: &Interrompida) -> String {
    let mut m = format!("## Execução anterior interrompida\n\nEsta mesma ação parou no meio ({}). O que ela fez continua na pasta: confira e continue dali, sem refazer o que já está certo.\n", i.motivo.trim().trim_end_matches('.'));
    if !i.arquivos.is_empty() {
        m.push_str(&format!("\nArquivos que ela já mudou: {}\n", i.arquivos.iter().map(|a| format!("`{a}`")).collect::<Vec<_>>().join(", ")));
    }
    if !i.passos.is_empty() {
        m.push_str(&format!("\nÚltimos passos dela:\n{}\n", i.passos.iter().map(|p| format!("- {p}")).collect::<Vec<_>>().join("\n")));
    }
    m
}

/// O bloco "Scripts de teste" do QA: em que linguagens escrever neste PC e os
/// scripts que a task já tem.
pub fn bloco_scripts(task: &Task, com_playwright: bool) -> String {
    let mut m = format!("## Scripts de teste\n\n{}", tipos_deste_pc("nenhum (use `nenhum`)"));
    if com_playwright {
        m.push_str("O projeto tem o Playwright: para um critério de tela, use o tipo `playwright`. O `conteudo` é um arquivo `.spec.ts` que começa com `import { test, expect } from '@playwright/test'` e tem um `test()` por critério. O `baseURL` já é o endereço do projeto no ar: navegue com `page.goto('/caminho')`. Ache os elementos pelo papel ou pelo texto (`getByRole`, `getByLabel`), espere com `expect(...)` (nunca com tempo fixo) e escreva no fim, com `console.log`, o que foi visto.\n");
    }
    let com_script: Vec<&ResultadoCriterio> = task.qa.last().map(|r| r.resultados.iter().filter(|r| !r.script.is_empty()).collect()).unwrap_or_default();
    if !com_script.is_empty() {
        m.push_str("\nEstes critérios já têm script. Leia o do critério que for testar: se ele ainda prova o critério, devolva o mesmo `tipo` com o `conteudo` vazio, e o app roda o mesmo arquivo. Só reescreva se ele estiver errado, instável ou incompleto.\n");
        for r in com_script {
            let status = match r.status {
                StatusCriterio::Passou => "passou",
                StatusCriterio::Falhou => "falhou",
                StatusCriterio::NaoTestado => "não conseguiu testar",
            };
            m.push_str(&format!("- {}: `{}` ({status} na última rodada)\n", r.id, scripts::caminho_relativo(&task.id, scripts_qa::PASTA, &r.script)));
        }
    }
    m.push('\n');
    m
}

/// Em que sistema e em que linguagens os scripts vão rodar.
fn tipos_deste_pc(se_nenhum: &str) -> String {
    let tipos: Vec<String> = scripts::tipos_disponiveis().into_iter().map(|(tipo, programa)| format!("`{tipo}` ({programa})")).collect();
    format!("Sistema: {}. Tipos de script que este PC roda: {}.\n", std::env::consts::OS, if tipos.is_empty() { se_nenhum.to_string() } else { tipos.join(", ") })
}

/// O bloco do Roteirista: as linguagens, as variáveis que o script vai receber e os
/// scripts que a task já tem, com o que aconteceu na última vez.
pub fn bloco_scripts_da_task(task: &Task, variaveis: &[String]) -> String {
    let mut m = format!("## Scripts da task\n\n{}", tipos_deste_pc("nenhum encontrado (escreva em `ps1` no Windows e em `sh` nos outros)"));
    if variaveis.is_empty() {
        m.push_str("Nenhuma variável de ambiente configurada: as que o script precisar, o dev preenche antes de rodar.\n");
    } else {
        m.push_str(&format!("Variáveis de ambiente que o script recebe quando o dev roda (você não tem os valores): {}.\n", variaveis.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", ")));
    }
    if !task.scripts.is_empty() {
        m.push_str("\nScripts que a task já tem:\n");
    }
    for s in &task.scripts {
        m.push_str(&format!("- [{}] {}: `{}`\n", s.nome, s.titulo, scripts::caminho_relativo(&task.id, scripts_da_task::PASTA, &s.arquivo)));
        if !s.problema.is_empty() {
            m.push_str(&format!("  Não roda: {}\n", s.problema));
        }
        if let Some(u) = s.ultima.as_ref().filter(|u| !u.ok) {
            let valores: Vec<String> = u.valores.iter().map(|(n, v)| format!("{n}={v}")).collect();
            m.push_str(&format!("  Última {}: falhou (código {:?}), com {}. Final da saída:\n\n```text\n{}\n```\n", if u.simulacao { "simulação" } else { "execução" }, u.codigo_saida, if valores.is_empty() { "nenhum argumento".to_string() } else { valores.join(", ") }, u.saida.trim()));
        }
    }
    m.push('\n');
    m
}

/// Nomes das variáveis (nunca os valores) e a lista dos dados de teste.
/// `disponiveis`: o processo deste agente recebeu as variáveis? (Dev e QA sim.)
fn bloco_ambiente(m: &mut String, ctx: &Contexto, disponiveis: bool) {
    if ctx.variaveis.is_empty() && ctx.dados.is_empty() {
        return;
    }
    m.push_str("## Ambiente de teste\n\n");
    if !ctx.variaveis.is_empty() {
        let nomes = ctx.variaveis.iter().map(|n| format!("`${n}`")).collect::<Vec<_>>().join(", ");
        if disponiveis {
            m.push_str(&format!("Variáveis de ambiente já definidas nos seus comandos de terminal: {nomes}. Use pelo nome; nunca imprima nem grave o valor (Constituição F3).\n"));
        } else {
            m.push_str(&format!("Variáveis de ambiente que o Desenvolvedor e o QA terão: {nomes}.\n"));
        }
    }
    if !ctx.dados.is_empty() {
        m.push_str(&format!("Dados de teste (leia o que precisar, não altere): {}\n", ctx.dados.join(", ")));
    }
    m.push('\n');
}

/// A proposta que ele mesmo escreveu e você ainda não aplicou: quem roda de novo
/// depois das respostas parte dela, em vez de começar do zero.
fn bloco_proposta(m: &mut String, texto: &str) {
    m.push_str(&format!("## Sua proposta anterior (ainda não aplicada: parta dela e mude só o que for preciso)\n\n{}\n\n", texto.trim()));
}

/// As perguntas que os agentes já fizeram: as respostas valem acima da spec e do
/// plano, e ninguém repete nem supõe a resposta das que seguem em aberto.
fn bloco_respostas(m: &mut String, task: &Task) {
    // Respondida depois da última execução: nenhum agente viu ainda.
    let ultima = task.execucoes.last().map(|e| e.em.as_str()).unwrap_or("");
    let (abertas, respondidas): (Vec<&Pergunta>, Vec<&Pergunta>) = task.perguntas.iter().partition(|p| p.aberta());
    if !respondidas.is_empty() {
        m.push_str("## Respostas do dev sobre o escopo (valem acima da spec e do plano)\n\n");
        for p in respondidas {
            let nova = if p.respondida_em.as_deref().unwrap_or("") >= ultima { " (nova: ajuste o que ela muda no que já foi feito)" } else { "" };
            let resposta = match p.situacao {
                SituacaoPergunta::Delegada => "o dev deixou a escolha com você: decida pelo mais simples e diga no JSON o que escolheu",
                _ => p.resposta.trim(),
            };
            m.push_str(&format!("- [{}]{nova} {} → {resposta}\n", p.id, p.texto));
        }
        m.push('\n');
    }
    if !abertas.is_empty() {
        m.push_str("## Perguntas ainda sem resposta (não repita nem suponha a resposta)\n\n");
        for p in abertas {
            m.push_str(&format!("- [{}] {}\n", p.id, p.texto));
        }
        m.push('\n');
    }
}

/// Suas intervenções ativas e as pendências em aberto. Valem acima do plano:
/// uma mudança de negócio no meio da task ou algo que depende de fora.
fn bloco_intervencoes(m: &mut String, task: &Task) {
    let notas: Vec<&crate::modelo::Nota> = task.notas.iter().filter(|n| n.ativa).collect();
    if !notas.is_empty() {
        m.push_str("## Intervenções do dev (valem acima da spec e do plano)\n\n");
        for n in notas {
            m.push_str(&format!("- [{}] {}\n", n.id, n.texto));
        }
        m.push('\n');
    }
    let abertas: Vec<&crate::modelo::Pendencia> = task.pendencias.iter().filter(|p| p.aberta()).collect();
    if !abertas.is_empty() {
        m.push_str("## Pendências em aberto (dependem de fora: não tente resolver nem aponte como erro)\n\n");
        for p in abertas {
            let refere = if p.refere.is_empty() { String::new() } else { format!(" (sobre {})", p.refere.trim_start_matches("gate:")) };
            m.push_str(&format!("- [{}]{refere} {}\n", p.id, p.texto));
        }
        m.push('\n');
    }
}

/// As regras de negócio do projeto (`.memoria/regras-de-negocio.json`): o que a
/// task não pode quebrar sem querer.
fn bloco_regras(m: &mut String, regras: &str) {
    if !regras.trim().is_empty() {
        m.push_str("## Regras de negócio do projeto (.memoria/regras-de-negocio.json)\n\nSe a task mudar uma delas, diga isso explicitamente.\n\n");
        m.push_str(regras.trim());
        m.push_str("\n\n");
    }
}

fn bloco_decisoes(m: &mut String, decisoes: &str) {
    // Só as entradas (## ...) importam; o cabeçalho do arquivo é explicação.
    let entradas = decisoes.find("\n## ").map(|i| &decisoes[i + 1..]).unwrap_or("");
    if !entradas.trim().is_empty() {
        m.push_str("## Decisões do projeto (.memoria/decisoes.md)\n\n");
        m.push_str(entradas.trim());
        m.push_str("\n\n");
    }
}

fn bloco_rodadas_anteriores(m: &mut String, task: &Task) {
    if task.revisoes.is_empty() {
        return;
    }
    m.push_str("## Rodadas anteriores de revisão\n\n");
    for r in &task.revisoes {
        m.push_str(&format!("Rodada {} (nota {:.1}):\n", r.rodada, r.nota));
        for a in &r.achados {
            let decisao = match a.decisao {
                DecisaoAchado::Pendente => "sem decisão".to_string(),
                DecisaoAchado::Aceito => "aceito pelo dev (deveria estar corrigido)".to_string(),
                DecisaoAchado::Descartado => format!("descartado pelo dev: {}", a.motivo_descarte),
                DecisaoAchado::Corrigido => "corrigido à mão pelo dev (confira)".to_string(),
                DecisaoAchado::Adiado => format!("adiado como pendência (não repita): {}", a.motivo_descarte),
            };
            m.push_str(&format!("- [{}] {}: {} — {decisao}\n", a.id, a.arquivo, a.problema));
        }
    }
    m.push('\n');
}

fn bloco_diff(m: &mut String, diff: Option<&Diff>) {
    let Some(d) = diff else { return };
    m.push_str("## Diff da task\n\n");
    m.push_str(&format!("```text\n{}\n```\n\n", d.estatistica.trim()));
    if !d.novos.is_empty() {
        m.push_str(&format!("Arquivos novos (ainda fora do Git; leia se precisar): {}\n\n", d.novos.join(", ")));
    }
    m.push_str("```diff\n");
    m.push_str(&d.texto);
    m.push_str("\n```\n");
    if d.truncado {
        m.push_str("\n(O diff foi cortado no limite do projeto. Leia os arquivos do fim da lista se precisar.)\n");
    }
    m.push('\n');
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::modelo::{Achado, Revisao, Severidade};
    use crate::spec;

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
        let ctx = Contexto { task: &task, spec_md: "", spec: &s, config: &config, decisoes: "", diff: None, instrucao: "", variaveis: &[], dados: &[], projetos: "", regras_de_negocio: "", qa_rodando: "", scripts: "", tipos_de_erro: &[] };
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
        let ctx = Contexto { task: &task, spec_md: "", spec: &s, config: &config, decisoes: "", diff: None, instrucao: "", variaveis: &[], dados: &[], projetos: "", regras_de_negocio: "", qa_rodando: "", scripts: "", tipos_de_erro: &[] };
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
        let ctx = Contexto { task: &task, spec_md: "", spec: &s, config: &config, decisoes: "", diff: None, instrucao: "", variaveis: &nomes, dados: &dados, projetos: "", regras_de_negocio: "", qa_rodando: "", scripts: "", tipos_de_erro: &[] };
        let m = mensagem(Acao::Qa, &ctx);
        assert!(m.contains("`$SENHA_QA`"));
        assert!(m.contains(".memoria/dados/pedido.json"));
        // O Especificador não precisa de ambiente.
        assert!(!mensagem(Acao::Especificar, &ctx).contains("Ambiente de teste"));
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
