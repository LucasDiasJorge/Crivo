//! Rodar scripts sem IA: os do QA, de novo, e os que você pediu no fim da task.

use std::collections::BTreeMap;
use std::path::Path;

use super::{avaliar_gate, gravar, VisaoTask};
use crate::ambiente::{self, Variavel};
use crate::andamento::{Andamento, Mascarado};
use crate::erro::Resultado;
use crate::gates::Conferencia;
use crate::modelo::{agora, AjusteCriterio, ConfigProjeto, Etapa, ResultadoCriterio, ScriptDaTask, StatusCriterio, Task};
use crate::rodando::{self, ProjetoNoAr};
use crate::scripts::{Playwright, Rodador};
use crate::{armazem, conferido, copia, multiprojeto, regra, scripts_da_task, spec};

/// O projeto no ar para o QA, se houver um comando configurado. Cai no `Drop`.
pub(super) fn subir_para_o_qa(codigo: &Path, config: &ConfigProjeto, vars: &[Variavel], andamento: &dyn Andamento) -> Resultado<Option<ProjetoNoAr>> {
    if config.qa_rodando.comando.trim().is_empty() {
        return Ok(None);
    }
    rodando::subir(codigo, &config.qa_rodando, &ambiente::pares(vars), andamento).map(Some)
}

/// Roda de novo os scripts do último QA, sem IA e sem custo: uma rodada nova, com
/// o que cada um mostrou. É o caminho depois de uma correção.
///
/// Com um `criterio`, roda só o dele, e o resultado entra na própria rodada: se o código
/// mudou depois dela, os outros continuam velhos, e o gate continua pedindo todos.
pub fn rodar_scripts_qa(projeto: &Path, id: &str, criterio: &str, andamento: &dyn Andamento) -> Resultado<VisaoTask> {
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
    let codigo_mudou = avaliar_gate(projeto, &task, &spec)?.qa_velho;
    let antes = conferido::antes(&membros);
    copia::conferir(&task)?;

    let andamento = &Mascarado { dentro: andamento, vars: &vars };
    let codigo = &membros[0].pasta;
    let no_ar = subir_para_o_qa(codigo, &config, &vars, andamento)?;
    let playwright = Playwright::achar(projeto, &membros, &config.qa_rodando.url);
    let rodador = Rodador { projeto, codigo, playwright, task_id: id, vars: &vars, andamento };
    let resultados = match so_este {
        Some(r) => vec![rodador.repetir(r, anterior, &spec)],
        None => rodador.repetir_rodada(anterior, &spec, codigo_mudou),
    };
    drop(no_ar);
    // Sem IA não há gasto a registrar: parar no meio não deixa uma rodada pela metade.
    if andamento.parou() {
        return Err(regra!("Você parou os scripts: o último QA continua como estava."));
    }

    let mut task = armazem::ler_task(projeto, id)?;
    if criterio.is_empty() {
        let (passaram, total) = (resultados.iter().filter(|r| r.status == StatusCriterio::Passou).count(), resultados.len());
        let rodada = task.abrir_rodada(agora(), resultados);
        task.registrar(format!("Scripts do QA de novo, rodada {rodada}: {passaram} de {total} critério(s) passaram."));
        antes.guardar(&membros, &task, Conferencia::Qa);
    } else {
        resultados.into_iter().for_each(|novo| trocar_resultado(&mut task, novo));
    }
    gravar(projeto, task)
}

/// Põe no último QA o que o script de um critério mostrou agora.
fn trocar_resultado(task: &mut Task, novo: ResultadoCriterio) {
    let Some(r) = task.ultimo_resultado(&novo.id) else { return };
    let criterio = novo.id.clone();
    // A frase inteira em cada caso: assim a tela consegue traduzir.
    let frase = match novo.status {
        StatusCriterio::Passou => format!("Script de {criterio} de novo: passou."),
        StatusCriterio::Falhou => format!("Script de {criterio} de novo: falhou."),
        StatusCriterio::NaoTestado => format!("Script de {criterio} de novo: não conseguiu testar."),
    };
    let adiado = r.ajuste == AjusteCriterio::Adiado;
    *r = novo;
    if adiado {
        task.encerrar_pendencias(&criterio, "o critério foi testado de novo");
    }
    task.registrar(frase);
}

/// O script pedido, com a task na etapa em que ele existe.
fn script_da_task<'a>(task: &'a mut Task, nome: &str) -> Resultado<&'a mut ScriptDaTask> {
    if task.etapa != Etapa::Concluida {
        return Err(regra!("Os scripts da task ficam na etapa Concluída; a task está em {}.", task.etapa.nome()));
    }
    task.scripts.iter_mut().find(|s| s.nome == nome).ok_or_else(|| regra!("A task não tem o script {nome}."))
}

/// Roda um script pedido por você, com os argumentos do formulário. `simular`: só
/// mostra o que faria. Falhar não é erro daqui: o resultado fica no script.
pub fn rodar_script(projeto: &Path, id: &str, nome: &str, valores: &BTreeMap<String, String>, simular: bool, andamento: &dyn Andamento) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    let script = script_da_task(&mut task, nome)?.clone();
    copia::conferir(&task)?;
    let codigo = copia::pasta_do_codigo(projeto, &task);
    let vars = ambiente::carregar(projeto, id)?;
    let arquivo = &script.arquivo;
    andamento.conta(if simular { format!("Simulando o script {arquivo}") } else { format!("Rodando o script {arquivo}") });
    let rodador = Rodador { projeto, codigo: &codigo, playwright: None, task_id: id, vars: &vars, andamento };
    let execucao = scripts_da_task::rodar(&rodador, &script, valores, simular)?;

    let mut task = armazem::ler_task(projeto, id)?;
    task.registrar(match (execucao.parada, execucao.ok, simular) {
        (true, ..) => format!("Você parou o script {arquivo} no meio."),
        (_, true, true) => format!("Script {arquivo} simulado."),
        (_, false, true) => format!("A simulação do script {arquivo} falhou."),
        (_, true, false) => format!("Script {arquivo} rodou e deu certo."),
        (_, false, false) => format!("Script {arquivo} rodou e falhou."),
    });
    script_da_task(&mut task, nome)?.ultima = Some(execucao);
    gravar(projeto, task)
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
    gravar(projeto, task)
}

#[cfg(test)]
mod testes {
    use crate::fluxo::apoio::*;

    /// Depois da correção, os scripts do QA rodam sozinhos e abrem o gate.
    #[cfg(not(windows))]
    #[test]
    fn scripts_do_qa_rodam_de_novo_sem_ia() {
        let p = ProjetoTeste::novo("scripts");
        let id = criar_task(&p.0, "Frete").unwrap().task.id;
        salvar_spec(&p.0, &id, "# Frete\n\n## Objetivo\nFrete.\n\n## Critérios de aceite\n- CA-01: Dado um pedido, quando fecha, então o frete é 0\n").unwrap();
        armazem::gravar(&armazem::pasta_task(&p.0, &id).unwrap().join("testes/ca-01.sh"), "cat frete.txt; grep -qx 0 frete.txt").unwrap();
        std::fs::write(p.0.join("frete.txt"), "15\n").unwrap();
        let mut t = p.task(&id);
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
        let ctx = Contexto { task: &t, spec_md: "", spec: &s, config: &config, decisoes: "", diff: None, instrucao: "", variaveis: &[], dados: &[], anexos: &[], projetos: "", regras_de_negocio: "", qa_rodando: "", scripts: "", tipos_de_erro: &[] };
        assert!(prompts::mensagem(Acao::CorrigirQa, &ctx).contains(&format!("`bash .memoria/tasks/{id}/testes/ca-01.sh`")));

        // Ainda com o defeito: outra rodada, e continua reprovado.
        let v = rodar_scripts_qa(&p.0, &id, "", &Mudo).unwrap();
        assert!(!v.gate.passou && v.task.qa[1].resultados[0].status == StatusCriterio::Falhou);
        // Corrigido: o mesmo script passa, e o gate também.
        std::fs::write(p.0.join("frete.txt"), "0\n").unwrap();
        let v = rodar_scripts_qa(&p.0, &id, "", &Mudo).unwrap();
        let r = &v.task.qa[2].resultados[0];
        assert!(v.gate.passou, "{:?}", v.gate.checagens);
        assert_eq!((r.evidencia.as_str(), r.observacao.as_str()), ("0", "Este mesmo script falhou na rodada 2 e agora passa."));
        assert!(tabela_evidencias(&p.0, &id).unwrap().contains("(script `ca-01.sh`, 2 execuções iguais)"));
        assert!(v.task.execucoes.is_empty(), "sem IA");
        // Parar não deixa uma rodada pela metade.
        assert!(rodar_scripts_qa(&p.0, &id, "", &Gravador::parado()).is_err());
        assert_eq!(p.task(&id).qa.len(), 3);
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
        let mut t = p.task(&id);
        t.etapa = Etapa::Qa;
        let linha = |n: &str, texto: &str| ResultadoCriterio { id: format!("CA-{n}"), criterio: texto.into(), status: StatusCriterio::Falhou, como: "c".into(), evidencia: "e".into(), script: format!("ca-{n}.sh"), ..Default::default() };
        t.qa.push(RodadaQa { rodada: 1, em: "2026-01-01T10:00:00-03:00".into(), resultados: vec![linha("01", "um"), linha("02", "dois")] });
        t.codigo_alterado_em = Some("2026-01-01T11:00:00-03:00".into());
        armazem::gravar_task(&p.0, &t).unwrap();
        std::fs::write(p.0.join("certo.txt"), "").unwrap();
        marcar_criterio(&p.0, &id, "CA-02", Marca::NaoPassou, &prova("Vi falhar.", "")).unwrap();
        let parado = Gravador::parado();
        let rodar = |criterio: &str, parou: bool| rodar_scripts_qa(&p.0, &id, criterio, if parou { &parado } else { &Mudo });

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
            let r = Rodador { projeto: &p.0, codigo: &p.0, playwright: None, task_id: &id, vars: &vars, andamento: &Mudo };
            scripts_da_task::gravar_resposta(&r, &mut v).unwrap();
            saidas::aplicar(Acao::Scripts, &v, t, &spec::analisar("")).unwrap();
            armazem::gravar_task(&p.0, t).unwrap();
        };
        escrever(&mut t, conteudo, "DB_SENHA");
        let s = &t.scripts[0];
        assert_eq!((s.nome.as_str(), s.arquivo.as_str(), s.simula, s.problema.as_str()), ("inserir-configuracao", "inserir-configuracao.sh", true, ""));

        let rodar = |tela: &str, simular| rodar_script(&p.0, &id, "inserir-configuracao", &BTreeMap::from([("tela".to_string(), tela.to_string())]), simular, &Mudo);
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
}
