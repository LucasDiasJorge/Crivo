//! O que uma execução precisa saber antes de chamar a IA, e o pedido que sai disso. Tudo o
//! que pode dar errado aqui falha sem gastar um token.

use std::path::Path;

use crate::ambiente::{self, Variavel};
use crate::equipe::{self, Perfil};
use crate::erro::Resultado;
use crate::ferramentas::Pedido;
use crate::fluxo::montar_sistema;
use crate::gates::Conferencia;
use crate::git::Diff;
use crate::modelo::{ConfigAgente, ConfigProjeto, DecisaoAchado, Ferramenta, RodadaQa, Task};
use crate::multiprojeto::{self, Membro};
use crate::prompts::{self, Acao, Contexto};
use crate::rodando::{self, Navegador, ProjetoNoAr};
use crate::scripts::{Playwright, AMBIENTE_FIXO};
use crate::spec::{self, Spec};
use crate::{analises, anexos_da_task, armazem, copia, erros_repetidos, regra, workspace};

/// O que uma execução precisa saber antes de chamar a IA.
pub(super) struct Cena<'a> {
    pub(super) projeto: &'a Path,
    pub(super) id: &'a str,
    pub(super) acao: Acao,
    pub(super) instrucao: &'a str,
    pub(super) perfil: &'static Perfil,
    pub(super) ajustes: ConfigAgente,
    pub(super) task: Task,
    pub(super) spec_md: String,
    pub(super) spec: Spec,
    pub(super) membros: Vec<Membro>,
    pub(super) config: ConfigProjeto,
    pub(super) vars: Vec<Variavel>,
    pub(super) diff: Option<Diff>,
    pub(super) playwright: Option<Playwright>,
}

impl<'a> Cena<'a> {
    pub(super) fn preparar(projeto: &'a Path, id: &'a str, acao: Acao, instrucao: &'a str) -> Resultado<Self> {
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
        let diff = if acao.precisa_diff() { Some(multiprojeto::diff_combinado(&membros, config.limite_diff)?) } else { None };
        if diff.as_ref().is_some_and(|d| d.texto.trim().is_empty() && d.novos.is_empty()) {
            match acao {
                Acao::Revisar => return Err(regra!("Não há mudanças para revisar (diff vazio contra `{}`).", config.branch_base)),
                Acao::Atualizar => return Err(regra!("Não há código novo em relação a `{}`. Confira se a pasta do projeto está na branch desta task.", config.branch_base)),
                _ => {}
            }
        }
        Ok(Cena {
            perfil: equipe::perfil(acao.papel()),
            // Uma ação pode ter o seu modelo: um barato para corrigir teste, um forte para implementar.
            ajustes: equipe::config_de(acao.papel(), &config).para_a_acao(acao.id()),
            vars: ambiente::carregar(projeto, id)?,
            playwright: Playwright::achar(projeto, &membros, &config.qa_rodando.url),
            projeto,
            id,
            acao,
            instrucao,
            task,
            spec_md,
            spec,
            membros,
            config,
            diff,
        })
    }

    pub(super) fn testando(&self) -> bool {
        matches!(self.acao, Acao::Qa | Acao::RetestarQa)
    }

    /// Quem dá um resultado que só vale para o código que viu.
    pub(super) fn conferencia(&self) -> Option<Conferencia> {
        match self.acao {
            Acao::Revisar => Some(Conferencia::Revisao),
            _ => self.testando().then_some(Conferencia::Qa),
        }
    }

    /// Onde o agente trabalha.
    pub(super) fn codigo(&self) -> &Path {
        &self.membros[0].pasta
    }

    /// O chat do VS Code já está aberto: as variáveis não chegam até ele.
    pub(super) fn no_vscode(&self) -> bool {
        self.ajustes.ferramenta == Ferramenta::CopilotVscode
    }

    pub(super) fn pedido(&self, dir_app: &Path, no_ar: Option<&ProjetoNoAr>) -> Resultado<Pedido> {
        let Cena { projeto, id, membros, config, task, .. } = self;
        let navegador = Navegador::escolher(&config.qa_rodando, no_ar.is_some(), self.ajustes.ferramenta);
        // Só os nomes vão para o prompt; os valores, só para o processo de quem testa.
        let todas: Vec<String> = self.vars.iter().map(|v| v.nome.clone()).collect();
        let scripts = match self.acao {
            _ if self.testando() => prompts::bloco_scripts(task, self.playwright.is_some()),
            // Aqui os nomes vão sempre: quem recebe os valores é o script, rodado pelo app.
            Acao::Scripts => prompts::bloco_scripts_da_task(task, &todas),
            _ => String::new(),
        };
        let mensagem = prompts::mensagem(
            self.acao,
            &Contexto {
                task,
                spec_md: &self.spec_md,
                spec: &self.spec,
                config,
                decisoes: &workspace::decisoes_em_vigor(projeto),
                diff: self.diff.as_ref(),
                instrucao: self.instrucao,
                variaveis: if self.no_vscode() { &[] } else { &todas },
                dados: &ambiente::listar_dados(projeto, Some(id))?.into_iter().map(|d| d.caminho).collect::<Vec<_>>(),
                anexos: &anexos_da_task::para_o_prompt(projeto, id)?,
                projetos: &multiprojeto::bloco_para_prompt(membros),
                // No máximo 40 linhas: vão em toda execução.
                regras_de_negocio: &regras_de_negocio(membros, 40),
                qa_rodando: &no_ar.map(|n| rodando::bloco_para_prompt(n, navegador)).unwrap_or_default(),
                scripts: &scripts,
                tipos_de_erro: &if self.acao == Acao::Revisar { erros_repetidos::tipos_usados(projeto) } else { Vec::new() },
            },
        );

        let mut p = Pedido::novo(self.perfil, &self.ajustes, config, self.codigo(), &multiprojeto::constituicao_do_principal(membros))?;
        p.sistema = montar_sistema(projeto, dir_app, self.acao.papel(), config).texto;
        p.mensagem = mensagem;
        p.negar.extend(multiprojeto::bloqueios_fora_do_principal(membros));
        p.edita = self.perfil.edita_codigo;
        // Os workspaces entram para o agente ler o CLAUDE.md e os anexos deles.
        p.diretorios_extras = multiprojeto::pastas_extras(membros).into_iter().chain(workspace::do_projeto(projeto)).collect();
        if !self.no_vscode() {
            // O QA experimenta os scripts no mesmo ambiente em que o app vai rodá-los.
            if self.testando() {
                p.ambiente.extend(AMBIENTE_FIXO.iter().map(|(k, v)| (k.to_string(), v.to_string())));
            }
            if self.perfil.recebe_ambiente {
                p.ambiente.extend(ambiente::pares(&self.vars));
            }
        }
        if navegador == Navegador::DoApp {
            p.mcp = Some(rodando::mcp_navegador(&config.qa_rodando, &armazem::pasta_task(projeto, id)?.join("evidencias")));
            p.permitir_extra = vec!["mcp__playwright".into()];
        }
        Ok(p)
    }
}

/// O que precisa existir antes de cada ação (falhar aqui não gasta token).
pub(in crate::fluxo) fn conferir_pre_condicoes(acao: Acao, task: &Task, spec: &Spec) -> Resultado<()> {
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

/// Os critérios da spec que não têm resultado nesta rodada.
pub(crate) fn faltam_no_qa<'a>(spec: &'a Spec, rodada: &RodadaQa) -> Vec<&'a str> {
    spec.criterios.iter().map(|c| c.id.as_str()).filter(|id| !rodada.resultados.iter().any(|r| r.id == *id)).collect()
}

/// As regras de negócio mapeadas. Num workspace, as de cada projeto, dividindo o
/// limite entre eles.
fn regras_de_negocio(membros: &[Membro], maximo: usize) -> String {
    if !membros[0].so_memoria {
        return analises::ler_relatorio(&membros[0].pasta).map(|r| r.regras_para_prompt(maximo)).unwrap_or_default();
    }
    let com_regras: Vec<(&Membro, _)> = membros.iter().filter_map(|m| Some((m, analises::ler_relatorio(&m.pasta)?))).collect();
    let parte = (maximo / com_regras.len().max(1)).max(1);
    com_regras.iter().map(|(m, r)| format!("### {}\n{}", m.nome, r.regras_para_prompt(parte))).collect::<Vec<_>>().join("\n")
}

/// O teto de gasto que vale para a task (0 = sem teto).
pub(in crate::fluxo) fn teto_da_task(task: &Task, config: &ConfigProjeto) -> f64 {
    if config.teto_usd <= 0.0 {
        return 0.0; // você tirou o teto do projeto: o que liberou aqui perde o sentido
    }
    task.teto_usd.unwrap_or(config.teto_usd).max(config.teto_usd)
}
