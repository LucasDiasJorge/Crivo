//! Leva os scripts do QA que passaram para uma pasta de testes do projeto. Lá eles
//! são do time: vão para o Git e rodam no CI, sem o Crivo.
//!
//! ```text
//! tests/crivo/
//!   rodar.mjs                 roda todos: `node tests/crivo/rodar.mjs`
//!   playwright.config.cjs     só se houver um teste do Playwright
//!   003-login/ca-01.mjs       um arquivo por critério que passou
//! ```
//!
//! A cópia é do arquivo como está: nada de IA. O app só escreve nos arquivos que ele
//! mesmo criou; se houver outro no lugar, ele recusa.

use std::collections::BTreeMap;
use std::path::{Component, Path};

use serde::Serialize;
use serde_json::json;

use crate::ambiente;
use crate::armazem;
use crate::erro::Resultado;
use crate::modelo::{StatusCriterio, Task};
use crate::regra;
use crate::scripts::{self, Tipo, TIPOS};
use crate::scripts_qa;

const RODADOR: &str = include_str!("../modelos/rodar.mjs");
const CONFIG_PLAYWRIGHT: &str = include_str!("../modelos/playwright.config.cjs");

/// A primeira linha dos dois arquivos de apoio: diz que são do app.
const MARCA: &str = "// Criado pelo Crivo";

#[derive(Serialize, Clone, Debug)]
pub struct Exportados {
    /// `tests/crivo`, relativa ao projeto.
    pub pasta: String,
    /// Os testes copiados, relativos ao projeto.
    pub arquivos: Vec<String>,
    /// Como rodar todos.
    pub comando: String,
}

/// `memoria`: onde está a `.memoria`; `codigo`: onde os testes vão ficar.
pub fn exportar(memoria: &Path, codigo: &Path, task: &Task, destino: &str) -> Resultado<Exportados> {
    let destino = conferir_destino(destino)?;
    // O último resultado de cada critério: o que falhou por último não vai.
    let mut por_criterio: BTreeMap<&str, &str> = BTreeMap::new();
    for r in task.qa.last().iter().flat_map(|q| &q.resultados) {
        if r.status == StatusCriterio::Passou && Tipo::do_arquivo(&r.script).is_some() {
            por_criterio.insert(&r.id, &r.script);
        }
    }
    if por_criterio.is_empty() {
        return Err(regra!("Nenhum critério do último QA passou com um script."));
    }

    let vars = ambiente::carregar(memoria, &task.id)?;
    let de = armazem::pasta_task(memoria, &task.id)?.join(scripts_qa::PASTA);
    let mut textos = Vec::new();
    for arquivo in por_criterio.values() {
        let texto = scripts::ler(&de.join(arquivo)).ok_or_else(|| regra!("O script {arquivo} não está mais na pasta da task: rode o QA de novo."))?;
        // Aqui o arquivo passa a ir para o Git.
        let segredos = ambiente::segredos_no_texto(&texto, &vars);
        if !segredos.is_empty() {
            return Err(regra!("{arquivo} tem o valor de {} escrito nele. Peça ao QA para ler a variável de ambiente.", segredos.join(", ")));
        }
        textos.push((*arquivo, texto));
    }

    let raiz = codigo.join(&destino);
    let com_playwright = por_criterio.values().any(|a| Tipo::do_arquivo(a).is_some_and(Tipo::eh_playwright));
    let mut apoio = vec![("rodar.mjs", rodador()?)];
    if com_playwright {
        apoio.push(("playwright.config.cjs", CONFIG_PLAYWRIGHT.to_string()));
    }
    // Confere tudo antes de escrever o primeiro.
    for (nome, _) in &apoio {
        let atual = armazem::ler_ou_vazio(&raiz.join(nome));
        if !atual.is_empty() && !atual.starts_with(MARCA) {
            return Err(regra!("{destino}/{nome} já existe e não é do Crivo. Escolha outra pasta."));
        }
    }
    for (nome, texto) in &apoio {
        armazem::gravar(&raiz.join(nome), texto)?;
    }
    let mut arquivos = Vec::new();
    for (arquivo, texto) in textos {
        armazem::gravar(&raiz.join(&task.id).join(arquivo), &texto)?;
        arquivos.push(format!("{destino}/{}/{arquivo}", task.id));
    }
    Ok(Exportados { comando: format!("node {destino}/rodar.mjs"), pasta: destino, arquivos })
}

/// Uma pasta de dentro do projeto, com `/`.
fn conferir_destino(destino: &str) -> Resultado<String> {
    let limpo = destino.trim().replace('\\', "/");
    let limpo = limpo.trim_start_matches("./").trim_end_matches('/');
    let dentro = !limpo.is_empty() && Path::new(limpo).components().all(|c| matches!(c, Component::Normal(_)));
    // Espaço e aspas quebrariam o comando que a tela mostra.
    let simples = limpo.chars().all(|c| c.is_alphanumeric() || "/_-.".contains(c));
    if !dentro || !simples {
        return Err(regra!("Escolha uma pasta de dentro do projeto, sem espaços (ex.: tests/crivo)."));
    }
    if limpo.split('/').any(|p| p == armazem::PASTA_MEMORIA || p == ".git") {
        return Err(regra!("Essa pasta não vai para o Git. Escolha outra (ex.: tests/crivo)."));
    }
    Ok(limpo.to_string())
}

/// O rodador com as mesmas linguagens que o app sabe rodar.
fn rodador() -> Resultado<String> {
    let tipos: BTreeMap<&str, _> = TIPOS.iter().map(|t| (t.extensao, json!({ "programas": t.programas, "argumentos": t.argumentos }))).collect();
    Ok(RODADOR.replace("/*TIPOS*/ {}", &serde_json::to_string(&tipos)?))
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::modelo::{AjusteCriterio, ResultadoCriterio, RodadaQa};

    fn resultado(id: &str, status: StatusCriterio, script: &str) -> ResultadoCriterio {
        ResultadoCriterio {
            id: id.into(),
            criterio: String::new(),
            status,
            como: String::new(),
            evidencia: String::new(),
            script: script.into(),
            observacao: String::new(),
            orientacao: String::new(),
            ajuste: AjusteCriterio::Nenhum,
            nota_ajuste: String::new(),
        }
    }

    #[test]
    fn leva_so_o_que_passou_e_o_rodador_funciona() {
        let p = std::env::temp_dir().join(format!("crivo-exportar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        let testes = p.join(".memoria/tasks/001-x/testes");
        std::fs::create_dir_all(&testes).unwrap();
        std::fs::write(testes.join("ca-01.mjs"), "import { existsSync } from 'node:fs';\nprocess.exit(existsSync('.memoria') ? 0 : 1);\n").unwrap();
        std::fs::write(testes.join("ca-02.mjs"), "process.exit(1);\n").unwrap();
        let resultados = vec![resultado("CA-01", StatusCriterio::Passou, "ca-01.mjs"), resultado("CA-02", StatusCriterio::Falhou, "ca-02.mjs"), resultado("CA-03", StatusCriterio::Passou, "")];
        let task = Task { id: "001-x".into(), qa: vec![RodadaQa { rodada: 1, em: String::new(), resultados }], ..Default::default() };

        let feito = exportar(&p, &p, &task, "tests\\crivo/").unwrap();
        assert_eq!(feito.arquivos, ["tests/crivo/001-x/ca-01.mjs"]);
        let rodar = || std::process::Command::new("node").arg("tests/crivo/rodar.mjs").current_dir(&p).output().unwrap();
        let saida = rodar();
        assert!(saida.status.success(), "{}{}", String::from_utf8_lossy(&saida.stdout), String::from_utf8_lossy(&saida.stderr));
        std::fs::write(p.join("tests/crivo/001-x/ca-09.mjs"), "process.exit(1);\n").unwrap();
        assert_eq!(rodar().status.code(), Some(1));

        // De novo, atualiza; por cima do que não é dele, não.
        exportar(&p, &p, &task, "tests/crivo").unwrap();
        std::fs::write(p.join("tests/crivo/rodar.mjs"), "meu").unwrap();
        assert!(exportar(&p, &p, &task, "tests/crivo").is_err());

        // Um segredo escrito no script não vai para o Git.
        std::fs::create_dir_all(p.join(".memoria/ambiente")).unwrap();
        std::fs::write(p.join(".memoria/ambiente/comum.env"), "SENHA=abc12345\n").unwrap();
        std::fs::write(testes.join("ca-01.mjs"), "const s = 'abc12345';\n").unwrap();
        assert!(exportar(&p, &p, &task, "outra").unwrap_err().to_string().contains("SENHA"));
        assert!(!p.join("outra").exists());
        let _ = std::fs::remove_dir_all(&p);
    }

    #[test]
    fn so_aceita_uma_pasta_do_projeto() {
        for ruim in ["", "..", "../fora", "/etc", "a/../../b", ".memoria/x", ".git", "com espaço"] {
            assert!(conferir_destino(ruim).is_err(), "{ruim}");
        }
        assert_eq!(conferir_destino("./tests/crivo/").unwrap(), "tests/crivo");
    }
}
