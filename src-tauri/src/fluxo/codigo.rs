//! O código da task: branch, cópia só dela, testes do projeto e desfazer.

use std::path::Path;

use super::{abrir_task, gravar, visao, VisaoTask};
use crate::ambiente::{self, Variavel};
use crate::andamento::Andamento;
use crate::erro::Resultado;
use crate::gates::Conferencia;
use crate::modelo::{agora, Etapa, Task};
use crate::{armazem, conferido, copia, exportar, multiprojeto, regra, verificacao, voltar_atras, workspace};

/// Cria a branch da task (ou volta para ela) nos projetos dela.
pub fn criar_branch(projeto: &Path, id: &str, nome: &str, da_principal: bool) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    let feitos = copia::criar_branch(&multiprojeto::membros(projeto, &task), nome, da_principal)?;
    task.registrar(format!("Branch {} em {}.", nome.trim(), feitos.join(", ")));
    gravar(projeto, task)
}

/// Dá à task uma cópia do código só dela e prepara a pasta com o `comando_copia` de
/// cada projeto. Se a preparação falhar, a cópia fica: o erro diz o que rodar nela.
pub fn criar_copia(projeto: &Path, id: &str, nome: &str, andamento: &dyn Andamento) -> Resultado<VisaoTask> {
    let mut task = armazem::ler_task(projeto, id)?;
    if task.etapa == Etapa::Concluida {
        return Err(regra!("A task já terminou: não precisa mais de uma cópia do código."));
    }
    andamento.conta("Criando a cópia do código…".into());
    task.copias = copia::criar(&multiprojeto::membros(projeto, &task), &task, nome)?;
    // O código que os agentes veem agora é outro.
    task.codigo_alterado_em = task.codigo_alterado_em.is_some().then(agora);
    task.registrar(format!("A task tem uma cópia do código, na branch {}: {}.", nome.trim(), task.copias[0].raiz));
    armazem::gravar_task(projeto, &task)?;
    let vars = ambiente::carregar(projeto, id)?;
    for m in multiprojeto::membros(projeto, &task).iter().filter(|m| m.casa != m.pasta && !m.config.comando_copia.trim().is_empty()) {
        if andamento.parou() {
            break;
        }
        let comando = &m.config.comando_copia;
        andamento.conta(format!("Preparando a cópia de {}: `{comando}`", m.nome));
        let v = verificacao::rodar(&m.pasta, comando, &ambiente::pares(&vars), andamento)?;
        if !v.ok && !andamento.parou() {
            let saida = verificacao::final_do_texto(&ambiente::mascarar(&v.saida, &vars), 600);
            return Err(regra!("A cópia foi criada em {}, mas `{comando}` falhou nela. Rode de novo naquela pasta. Final da saída: {saida}", m.pasta.display()));
        }
    }
    abrir_task(projeto, id)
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
    gravar(projeto, task)
}

/// Roda o comando de teste do projeto, que o gate cobra do Implementar ao QA.
/// Com mais de um projeto, roda o comando de teste de cada um (multiprojeto.rs).
pub fn rodar_verificacao(projeto: &Path, id: &str, andamento: &dyn Andamento) -> Resultado<VisaoTask> {
    match verificar(projeto, id, &ambiente::carregar(projeto, id)?, andamento)? {
        Some(task) => visao(projeto, task),
        None => Err(regra!("Você parou a verificação: a anterior continua como estava.")),
    }
}

/// Roda os testes do projeto e grava o resultado, com o código que eles viram.
/// `None`: você parou no meio, e nada muda.
pub(super) fn verificar(projeto: &Path, id: &str, vars: &[Variavel], andamento: &dyn Andamento) -> Resultado<Option<Task>> {
    let task = armazem::ler_task(projeto, id)?;
    copia::conferir(&task)?;
    let membros = multiprojeto::membros(projeto, &task);
    let antes = conferido::antes(&membros);
    let mut resultado = multiprojeto::verificar_todos(&membros, &ambiente::pares(vars), andamento)?;
    // Parar mata o comando, e ele sai com erro: sem conferir, pareceria um teste quebrado.
    if andamento.parou() {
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

#[cfg(test)]
mod testes {
    use crate::fluxo::apoio::*;

    /// Com a cópia, o agente, os testes e o diff são dela; a pasta do projeto não muda.
    #[cfg(not(windows))]
    #[test]
    fn a_task_trabalha_na_copia_do_codigo() {
        let (p, id) = projeto_com_teste("na-copia");
        mudar_config(&p, |c| c.comando_copia = "echo pronto > preparada.txt; echo preparada.txt >> .git/info/exclude 2>/dev/null; true".into());
        let v = criar_copia(&p.0, &id, "task/x", &Mudo).unwrap();
        let copia = PathBuf::from(&v.task.copias[0].pasta);
        assert!(copia.join("preparada.txt").is_file() && v.branch.as_deref() == Some("task/x"));
        std::fs::remove_file(copia.join("preparada.txt")).unwrap();

        let v = agente(&p, &id, Acao::Implementar, "echo 'certo, na cópia' > soma.txt", relato());
        assert!(v.gate.passou, "{:?}", v.gate.checagens);
        assert_eq!(std::fs::read_to_string(p.0.join("soma.txt")).unwrap(), "certo\n");
        assert_eq!(std::fs::read_to_string(copia.join("soma.txt")).unwrap(), "certo, na cópia\n");
        assert_eq!(mudados(&v), ["soma.txt"]);
        // Desfazer também é na cópia.
        desfazer_execucao(&p.0, &id, false).unwrap();
        assert_eq!(std::fs::read_to_string(copia.join("soma.txt")).unwrap(), "certo\n");

        assert!(apagar_task(&p.0, &id).is_err());
        let v = tirar_copia(&p.0, &id).unwrap();
        assert!(v.task.copias.is_empty() && !copia.exists() && armazem::arquivo_config(&p.0).is_file());
        apagar_task(&p.0, &id).unwrap();
    }

    /// Lint e tipos rodam junto dos testes, e o gate diz qual falhou.
    #[cfg(not(windows))]
    #[test]
    fn checagens_do_projeto_travam_como_os_testes() {
        let (p, id) = projeto_com_teste("checagens");
        let checagem = |nome: &str, comando: &str| ChecagemDoProjeto { nome: nome.into(), comando: comando.into() };
        mudar_config(&p, |c| c.checagens = vec![checagem("Lint", "grep -q lint soma.txt"), checagem("Vazia", " ")]);
        let v = rodar_verificacao(&p.0, &id, &Mudo).unwrap();
        let r = v.task.verificacao.as_ref().unwrap();
        assert_eq!(r.partes.iter().map(|x| (x.nome.as_str(), x.ok)).collect::<Vec<_>>(), [("Lint", false), ("Testes", true)]);
        assert!(!v.gate.passou && v.gate.checagens[0].detalhe == "Não passou: Lint.", "{:?}", v.gate.checagens);
        // Sem comando de teste, só elas valem.
        mudar_config(&p, |c| c.comando_teste.clear());
        std::fs::write(p.0.join("soma.txt"), "lint\n").unwrap();
        assert!(rodar_verificacao(&p.0, &id, &Mudo).unwrap().gate.passou);
    }

    #[cfg(not(windows))]
    #[test]
    fn parar_os_testes_nao_perde_o_trabalho_do_desenvolvedor() {
        let (p, id) = projeto_com_teste("parar");
        roteiro(&p, "echo 'certo, com a mudança' > soma.txt", relato());
        let andamento = Gravador { para_em: Some("Rodando os testes do projeto"), ..Default::default() };
        let v = executar(&p.0, &p.0, &id, Acao::Implementar, "", &andamento).unwrap();
        assert!(v.task.implementacao.is_some() && v.task.execucoes[0].ok && v.voltar_atras.is_some());
        assert!(v.task.verificacao.is_none() && v.gate.falta_verificar);
        assert!(andamento.linhas.borrow().last().unwrap().starts_with("Você parou os testes do projeto"));

        // Ele parou para perguntar: você vê a pergunta na hora, e o gate cobra os testes.
        let mut pergunta = relato();
        pergunta["perguntas"] = serde_json::json!([{"texto": "Arredonda como?", "motivo": "", "opcoes": []}]);
        let v = agente(&p, &id, Acao::Implementar, "", pergunta);
        assert!(v.task.perguntas_abertas() == 1 && v.task.verificacao.is_none() && v.gate.falta_verificar);

        // Sem comando de teste, não há o que rodar nem o que cobrar.
        mudar_config(&p, |c| c.comando_teste.clear());
        let v = agente(&p, &id, Acao::Implementar, "", relato());
        assert!(v.task.verificacao.is_none() && !v.gate.falta_verificar);
    }
}
