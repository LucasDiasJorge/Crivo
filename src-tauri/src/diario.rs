//! O diário da execução: o que está rodando (ou rodou por último), linha a linha.
//!
//! O widget, o celular e o outro PC acompanham por aqui, porque não ficam esperando a
//! resposta do comando.

use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};

use crate::claude::PENSAMENTO;
use crate::erro::Resultado;
use crate::painel::ResumoPainel;

/// Quantos pensamentos ficam à mão para o widget.
const PENSAMENTOS: usize = 5;
/// Uma execução que fala demais não enche a memória.
const LINHAS: usize = 500;

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct EstadoDiario {
    /// Título da execução em andamento; `None` quando nada roda.
    pub executando: Option<String>,
    pub task_id: String,
    /// Todas as linhas da execução atual (ou da última).
    pub linhas: Vec<String>,
    /// Os últimos pensamentos do agente, do mais novo para o mais antigo (já estão nas linhas).
    #[serde(skip)]
    pensamentos: Vec<String>,
    /// Erro da última execução, se falhou.
    pub erro: String,
    /// Conta as execuções: quem acompanha sabe que começou outra.
    pub geracao: u64,
    /// O que a última execução devolveu, em JSON (o outro PC busca no fim).
    #[serde(skip)]
    resultado: String,
}

#[derive(Default)]
pub struct Diario(Mutex<EstadoDiario>);

impl Diario {
    fn trava(&self) -> MutexGuard<'_, EstadoDiario> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn comecar(&self, titulo: &str, task_id: &str) {
        let mut d = self.trava();
        *d = EstadoDiario { executando: Some(titulo.to_string()), task_id: task_id.to_string(), geracao: d.geracao + 1, ..Default::default() };
    }

    pub fn linha(&self, linha: &str) {
        let mut d = self.trava();
        if d.linhas.len() < LINHAS {
            d.linhas.push(linha.to_string());
        }
        if let Some(pensamento) = linha.strip_prefix(PENSAMENTO) {
            d.pensamentos.insert(0, pensamento.to_string());
            d.pensamentos.truncate(PENSAMENTOS);
        }
    }

    pub fn terminar(&self, resultado: &Resultado<String>) {
        let mut d = self.trava();
        d.executando = None;
        match resultado {
            Ok(json) => d.resultado = json.clone(),
            Err(e) => d.erro = e.to_string(),
        }
    }

    /// Só as linhas a partir de `desde` (quem acompanha já tem as anteriores).
    pub fn ler(&self, desde: usize) -> EstadoDiario {
        let d = self.trava();
        EstadoDiario {
            executando: d.executando.clone(),
            task_id: d.task_id.clone(),
            linhas: d.linhas.iter().skip(desde).cloned().collect(),
            erro: d.erro.clone(),
            geracao: d.geracao,
            ..Default::default()
        }
    }

    pub fn resultado(&self) -> String {
        self.trava().resultado.clone()
    }

    /// Põe no resumo dos widgets o que está rodando agora.
    pub fn no_painel(&self, resumo: &mut ResumoPainel) {
        let d = self.trava();
        resumo.executando = d.executando.clone();
        resumo.ultima_linha = d.linhas.last().cloned().unwrap_or_default();
        resumo.pensamentos = d.pensamentos.clone();
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn entrega_so_as_linhas_novas() {
        let d = Diario::default();
        d.comecar("QA", "001-a");
        d.linha("um");
        d.linha("dois");
        let parte = d.ler(1);
        assert_eq!(parte.linhas, ["dois"]);
        assert_eq!(parte.executando.as_deref(), Some("QA"));
        d.terminar(&Err(crate::regra!("falhou")));
        let fim = d.ler(0);
        assert_eq!((fim.executando, fim.erro.as_str(), fim.geracao), (None, "falhou", 1));
    }

    #[test]
    fn guarda_os_ultimos_pensamentos_e_o_resultado_ate_a_proxima() {
        let d = Diario::default();
        d.comecar("QA", "001-a");
        (1..=6).for_each(|i| d.linha(&format!("{PENSAMENTO}ideia {i}")));
        d.linha("Read a.ts");
        assert_eq!(d.trava().pensamentos, ["ideia 6", "ideia 5", "ideia 4", "ideia 3", "ideia 2"]);
        assert_eq!(d.ler(6).linhas, ["Read a.ts"]);
        d.terminar(&Ok("{}".into()));
        assert_eq!(d.resultado(), "{}");
        d.comecar("QA", "001-a");
        assert!(d.trava().pensamentos.is_empty() && d.resultado().is_empty());
    }
}
