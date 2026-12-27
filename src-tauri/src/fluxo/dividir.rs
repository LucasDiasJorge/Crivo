//! Repartir uma task grande em várias, em ordem.

use std::path::Path;

use serde::Deserialize;

use super::{gravar, nova_task, VisaoTask};
use crate::erro::Resultado;
use crate::modelo::{Etapa, Task};
use crate::spec::{self, Spec};
use crate::{armazem, regra};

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
    conferir_partes(&spec, partes)?;

    let total = partes.len();
    let mut anterior = id.to_string();
    let mut fora = Vec::new();
    for (i, parte) in partes.iter().enumerate().skip(1) {
        let mut nova = Task {
            tipo: task.tipo,
            pequena: task.pequena,
            projetos: task.projetos.clone(),
            notas: task.notas.clone(),
            tags: task.tags.clone(),
            depende_de: Some(anterior.clone()),
            dividida: i + 1 < total,
            ..nova_task(projeto, &parte.titulo)?
        };
        let nota = format!("Parte {} de {total} de {id}. Vem depois de {anterior}.", i + 1);
        armazem::gravar_spec(projeto, &nova.id, &spec_da_parte(&spec_md, &spec, parte, &nota))?;
        nova.registrar(format!("Criada ao dividir {id}: parte {} de {total}.", i + 1));
        armazem::gravar_task(projeto, &nova)?;
        fora.push(format!("- {} (fica para {})", parte.titulo.trim(), nova.id));
        anterior = nova.id;
    }

    let ja_fora = spec.texto_da_secao(spec::FORA_DO_ESCOPO);
    let ja_fora = if ja_fora.trim_matches(|c: char| c == '-' || c.is_whitespace()).is_empty() { "" } else { ja_fora };
    let texto = spec::substituir_secao(&spec_md, "Critérios de aceite", &criterios_da_parte(&spec, &partes[0], false));
    armazem::gravar_spec(projeto, id, &spec::substituir_secao(&texto, "Fora do escopo", format!("{ja_fora}\n{}", fora.join("\n")).trim()))?;
    task.dividida = true;
    task.registrar(format!("Task dividida em {total}: o resto ficou em {} task(s) nova(s), em ordem.", total - 1));
    gravar(projeto, task)
}

fn conferir_partes(spec: &Spec, partes: &[ParteDaTask]) -> Resultado<()> {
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
    Ok(())
}

/// A mesma spec, com o título, a nota de onde ela veio e só os critérios da parte.
fn spec_da_parte(spec_md: &str, spec: &Spec, parte: &ParteDaTask, nota: &str) -> String {
    let titulo = format!("# {}", parte.titulo.trim());
    let com_titulo = spec_md.lines().map(|l| if l.starts_with("# ") { titulo.as_str() } else { l }).collect::<Vec<_>>().join("\n");
    let contexto = format!("{}\n\n{nota}", spec.texto_da_secao("contexto"));
    spec::substituir_secao(&spec::substituir_secao(&com_titulo, "Contexto", contexto.trim_start()), "Critérios de aceite", &criterios_da_parte(spec, parte, true))
}

/// As linhas dos critérios de uma parte, numeradas de novo nas tasks novas (o QA e o
/// plano de cada uma falam dos critérios dela).
fn criterios_da_parte(spec: &Spec, parte: &ParteDaTask, renumerar: bool) -> String {
    let deles = spec.criterios.iter().filter(|c| parte.criterios.contains(&c.id)).enumerate();
    deles
        .map(|(i, c)| {
            let marca = if c.prova == spec::Prova::Livre { String::new() } else { format!(" [{}]", c.prova.marca()) };
            format!("- {}{marca}: {}", if renumerar { format!("CA-{:02}", i + 1) } else { c.id.clone() }, c.texto)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod testes {
    use crate::fluxo::apoio::*;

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
        p.mudar(&id, |t| t.etapa = Etapa::Concluida);
        assert!(!trava());
    }
}
