//! O que só cada ação leva: o contexto que ela usa e o pedido, no fim.

use super::blocos::{bloco_ambiente, bloco_decisoes, bloco_diff, bloco_proposta, bloco_regras, bloco_rodadas_anteriores};
use super::Contexto;
use crate::fluxo::faltam_no_qa;
use crate::modelo::{DecisaoAchado, Proposta, Reject, TipoDaTask};
use crate::spec::{Criterio, Prova};
use crate::{scripts, scripts_qa};

pub fn perguntar(m: &mut String, ctx: &Contexto) {
    bloco_decisoes(m, ctx.decisoes);
    bloco_regras(m, ctx.regras_de_negocio);
    m.push_str("## Pedido\n\nPergunte o que falta decidir no escopo desta task, seguindo a sua skill.\n");
}

pub fn especificar(m: &mut String, ctx: &Contexto) {
    bloco_decisoes(m, ctx.decisoes);
    bloco_regras(m, ctx.regras_de_negocio);
    if let Some(Proposta::Spec { texto, .. }) = &ctx.task.proposta {
        bloco_proposta(m, texto);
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

pub fn planejar(m: &mut String, ctx: &Contexto) {
    bloco_decisoes(m, ctx.decisoes);
    bloco_regras(m, ctx.regras_de_negocio);
    bloco_ambiente(m, ctx, false);
    if let Some(Proposta::Plano { texto }) = &ctx.task.proposta {
        bloco_proposta(m, texto);
    }
    m.push_str("## Pedido\n\nEscreva o plano de implementação.\n");
}

pub fn atualizar(m: &mut String, ctx: &Contexto) {
    bloco_decisoes(m, ctx.decisoes);
    bloco_regras(m, ctx.regras_de_negocio);
    bloco_diff(m, ctx.diff);
    m.push_str("## Pedido\n\nAtualize a task pelo código do diff, seguindo a sua skill.\n");
    if ctx.task.pequena {
        m.push_str("\nEsta é uma task pequena: a spec tem só `# <título>`, `## Objetivo` e `## Critérios de aceite` (um; no máximo três), e `plano` vai vazio.\n");
    }
}

pub fn implementar(m: &mut String, ctx: &Contexto) {
    bloco_ambiente(m, ctx, true);
    if let Some(i) = ctx.task.implementacao.as_ref().filter(|i| i.da_branch) {
        m.push_str(&format!("## O que a branch já tem\n\n{}\n\n", i.resumo.trim()));
        if !i.pendencias.is_empty() {
            m.push_str(&format!("Falta:\n{}\n\n", i.pendencias.iter().map(|p| format!("- {p}")).collect::<Vec<_>>().join("\n")));
        }
        m.push_str("Parta desse código: complete o que falta e não refaça o que já cumpre a spec.\n\n");
    }
    m.push_str(if ctx.task.pequena {
        "## Pedido\n\nImplemente a task conforme a spec. É uma task pequena, sem plano: faça a menor mudança que cumpre os critérios. Se o código mostrar que ela é maior do que isso, não amplie: faça a parte segura e diga o que falta em `pendencias`.\n"
    } else {
        "## Pedido\n\nImplemente a task conforme a spec e o plano.\n"
    });
}

pub fn corrigir_verificacao(m: &mut String, ctx: &Contexto) {
    bloco_ambiente(m, ctx, true);
    m.push_str("## O que corrigir\n\n");
    match &ctx.task.verificacao {
        Some(v) => m.push_str(&format!(
            "O comando `{}` falhou (código {:?}). Final da saída:\n\n```text\n{}\n```\n",
            v.comando, v.codigo_saida, v.saida.trim()
        )),
        None => m.push_str("Rode o comando de teste e corrija o que falhar.\n"),
    }
}

pub fn corrigir_revisao(m: &mut String, ctx: &Contexto) {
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

pub fn corrigir_qa(m: &mut String, ctx: &Contexto) {
    bloco_ambiente(m, ctx, true);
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

pub fn revisar(m: &mut String, ctx: &Contexto) {
    bloco_decisoes(m, ctx.decisoes);
    bloco_regras(m, ctx.regras_de_negocio);
    bloco_rodadas_anteriores(m, ctx.task);
    if !ctx.tipos_de_erro.is_empty() {
        m.push_str(&format!("## Tipos de erro já usados neste projeto\n\nUse o mesmo nome em `tipo` quando a classe for a mesma: {}.\n\n", ctx.tipos_de_erro.iter().map(|t| format!("`{t}`")).collect::<Vec<_>>().join(", ")));
    }
    bloco_diff(m, ctx.diff);
    m.push_str("## Pedido\n\nRevise o diff seguindo a sua skill.\n");
}

/// O teste do QA. `reteste`: só os critérios que ainda precisam (os outros já têm prova) e
/// os que não entraram na rodada, porque você marcou só alguns.
pub fn testar(m: &mut String, ctx: &Contexto, reteste: bool) {
    bloco_ambiente(m, ctx, true);
    bloco_regras(m, ctx.regras_de_negocio);
    m.push_str(ctx.qa_rodando);
    m.push_str(ctx.scripts);
    if let Some(i) = ctx.task.implementacao.as_ref().filter(|i| !i.arquivos_alterados.is_empty()) {
        let qual = if i.correcao { "última correção" } else { "implementação" };
        m.push_str(&format!("Arquivos que a {qual} mudou: {}\n\n", i.arquivos_alterados.join(", ")));
    }
    let precisam: Vec<&str> = match ctx.task.qa.last().filter(|_| reteste) {
        Some(r) => r.resultados.iter().filter(|x| x.precisa_correcao()).map(|x| x.id.as_str()).chain(faltam_no_qa(ctx.spec, r)).collect(),
        None => Vec::new(),
    };
    let entra = |id: &str| precisam.is_empty() || precisam.contains(&id);
    criterios_a_testar(m, ctx.spec.criterios.iter().filter(|k| entra(&k.id)));
    rejects_a_testar(m, ctx.task.rejects.iter().filter(|r| entra(&r.criterio)));
    m.push_str("\n## Pedido\n\nTeste cada critério e devolva o script e a evidência de cada um.\n");
}

fn criterios_a_testar<'a>(m: &mut String, criterios: impl Iterator<Item = &'a Criterio>) {
    m.push_str("## Critérios a testar\n\n");
    let mut provas: Vec<Prova> = Vec::new();
    for k in criterios {
        let marca = if k.prova == Prova::Livre { String::new() } else { format!(" [{}]", k.prova.marca()) };
        m.push_str(&format!("- {}{marca}: {}\n", k.id, k.texto));
        if k.prova != Prova::Livre && !provas.contains(&k.prova) {
            provas.push(k.prova);
        }
    }
    if !provas.is_empty() {
        m.push_str("\nA marca entre colchetes é a prova que o dev pediu para o critério. Se não der para fazer assim, use `nao_testado` e diga o que falta:\n");
        provas.iter().for_each(|p| m.push_str(&format!("- `[{}]`: {}\n", p.marca(), p.pedido())));
    }
}

/// Os já resolvidos também: um script reescrito não pode deixar o caso voltar.
fn rejects_a_testar<'a>(m: &mut String, rejects: impl Iterator<Item = &'a Reject>) {
    let mut rejects = rejects.peekable();
    if rejects.peek().is_some() {
        m.push_str("\n## Rejects do QA do time\n\nUma pessoa testou a entrega e encontrou estes casos. O script do critério reproduz cada um, com os mesmos dados e passos, além do que ele já prova: só passa se o caso não acontecer mais.\n\n");
        rejects.for_each(|r| m.push_str(&format!("- {} ({}): {}\n", r.id, r.criterio, r.texto)));
    }
}

pub fn memoria(m: &mut String, ctx: &Contexto) {
    bloco_decisoes(m, ctx.decisoes);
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

pub fn scripts(m: &mut String, ctx: &Contexto) {
    bloco_decisoes(m, ctx.decisoes);
    bloco_regras(m, ctx.regras_de_negocio);
    if let Some(i) = &ctx.task.implementacao {
        m.push_str(&format!("## Relato do Desenvolvedor\n\n{}\n\nArquivos alterados: {}\n\n", i.resumo, i.arquivos_alterados.join(", ")));
    }
    m.push_str(ctx.scripts);
    m.push_str("Escreva o script do pedido abaixo, seguindo a sua skill.\n");
}
