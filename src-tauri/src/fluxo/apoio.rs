//! O que os testes do fluxo dividem: projetos descartáveis e um agente de mentira.

pub(crate) use std::collections::BTreeMap;
pub(crate) use std::path::{Path, PathBuf};

pub(crate) use super::*;
pub(crate) use crate::andamento::{Gravador, Mudo};
pub(crate) use crate::modelo::*;
pub(crate) use crate::prompts::{self, Acao, Contexto};
pub(crate) use crate::scripts::Rodador;
pub(crate) use crate::spec;
pub(crate) use crate::{ambiente, armazem, biblioteca, constituicao, equipe, multiprojeto, saidas, scripts_da_task, workspace};

/// Um projeto descartável, já preparado. Some no fim do teste.
pub struct ProjetoTeste(pub PathBuf);

impl ProjetoTeste {
    pub fn novo(nome: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("crivo-fluxo-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::projeto::preparar(&dir, false).unwrap();
        ProjetoTeste(dir)
    }
    pub fn task(&self, id: &str) -> Task {
        armazem::ler_task(&self.0, id).unwrap()
    }
    /// Muda a task direto no disco, sem passar por um caso de uso.
    pub fn mudar(&self, id: &str, mudanca: impl FnOnce(&mut Task)) {
        let mut t = self.task(id);
        mudanca(&mut t);
        armazem::gravar_task(&self.0, &t).unwrap();
    }
}

impl Drop for ProjetoTeste {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn prova(evidencia: &str, ressalva: &str) -> ProvaDaMarca {
    ProvaDaMarca { evidencia: evidencia.into(), ressalva: ressalva.into(), como_rodar: None }
}

/// Um workspace de teste, apagado no fim (Drop), com os projetos dados.
pub struct WorkspaceTeste(pub PathBuf);

impl WorkspaceTeste {
    pub fn novo(nome: &str, projetos: &[&Path]) -> Self {
        let lista: Vec<ProjetoDaTask> = projetos.iter().map(|p| ProjetoDaTask { pasta: p.display().to_string(), papel: String::new() }).collect();
        WorkspaceTeste(workspace::criar(nome, &lista).unwrap())
    }
}

impl Drop for WorkspaceTeste {
    fn drop(&mut self) {
        let _ = workspace::apagar(&self.0);
    }
}

/// Um projeto no Git com um teste de verdade (passa enquanto soma.txt disser
/// "certo") e uma task em Implementar. O `claude` dele é de mentira: veja `agente`.
#[cfg(not(windows))]
pub fn projeto_com_teste(nome: &str) -> (ProjetoTeste, String) {
    let p = ProjetoTeste::novo(nome);
    let rodar = |programa: &str, args: &[&str]| assert!(std::process::Command::new(programa).args(args).current_dir(&p.0).status().unwrap().success(), "{programa} {args:?}");
    std::fs::write(p.0.join("soma.txt"), "certo\n").unwrap();
    rodar("git", &["init", "-q", "-b", "main"]);
    rodar("git", &["add", "soma.txt"]);
    rodar("git", &["-c", "user.name=T", "-c", "user.email=t@exemplo.com", "commit", "-q", "-m", "1"]);
    // Quem grava o executável é outro processo: aberto para escrita aqui, ele não rodaria.
    std::fs::write(p.0.join(".memoria/molde.sh"), "#!/bin/sh\ncat > /dev/null\n. ./.memoria/roteiro.sh\n").unwrap();
    rodar("install", &["-m", "755", ".memoria/molde.sh", ".memoria/claude"]);
    let mut config = armazem::ler_config(&p.0);
    config.comando_teste = "grep certo soma.txt".into();
    config.executavel_claude = p.0.join(".memoria/claude").display().to_string();
    armazem::gravar_config(&p.0, &config).unwrap();

    let id = criar_task(&p.0, "Soma").unwrap().task.id;
    salvar_spec(&p.0, &id, "# Soma\n\n## Objetivo\nSomar.\n\n## Critérios de aceite\n- CA-01: Dado dois números, quando soma, então mostra o total\n").unwrap();
    p.mudar(&id, |t| t.etapa = Etapa::Implementar);
    (p, id)
}

/// Prepara a próxima execução: o agente roda `faz` na pasta do projeto e responde.
#[cfg(not(windows))]
pub fn roteiro(p: &ProjetoTeste, faz: &str, resposta: serde_json::Value) {
    let evento = serde_json::json!({"type": "result", "is_error": false, "structured_output": resposta, "total_cost_usd": 0, "duration_ms": 1, "usage": {}});
    std::fs::write(p.0.join(".memoria/roteiro.sh"), format!("{faz}\ncat <<'FIM'\n{evento}\nFIM\n")).unwrap();
}

#[cfg(not(windows))]
pub fn agente(p: &ProjetoTeste, id: &str, acao: Acao, faz: &str, resposta: serde_json::Value) -> VisaoTask {
    roteiro(p, faz, resposta);
    executar(&p.0, &p.0, id, acao, "", &Mudo).unwrap_or_else(|e| panic!("{}: {e}", acao.id()))
}

#[cfg(not(windows))]
pub fn relato() -> serde_json::Value {
    serde_json::json!({"resumo": "Feito.", "arquivos_alterados": ["soma.txt"], "testes_rodados": "", "pendencias": [], "perguntas": []})
}

pub fn mudar_config(p: &ProjetoTeste, mudar: impl FnOnce(&mut ConfigProjeto)) {
    let mut c = armazem::ler_config(&p.0);
    mudar(&mut c);
    salvar_config(&p.0, c).unwrap();
}

/// Uma task já concluída, para os testes dos scripts pedidos.
pub fn task_concluida(p: &ProjetoTeste, titulo: &str) -> Task {
    let id = criar_task(&p.0, titulo).unwrap().task.id;
    p.mudar(&id, |t| t.etapa = Etapa::Concluida);
    p.task(&id)
}

/// Os arquivos que a task mudou.
pub fn mudados(v: &VisaoTask) -> Vec<&str> {
    v.mudancas.arquivos.iter().map(|a| a.caminho.as_str()).collect()
}
