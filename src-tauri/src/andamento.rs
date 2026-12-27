//! O que uma execução longa (agente, testes, script, merge) precisa de quem a acompanha:
//! dizer que o processo nasceu, saber se pediram para parar e contar o que está fazendo.
//!
//! Quem executa só conhece esta interface. No app, quem acompanha é a vaga dos agentes,
//! o diário e a janela (`comandos/execucao.rs`); nos testes, `Mudo` ou `Gravador`.

use std::cell::RefCell;
use std::collections::VecDeque;

use crate::ambiente::{self, Variavel};

pub trait Andamento {
    /// O processo nasceu: com o PID, o botão Parar consegue encerrá-lo.
    fn iniciou(&self, _pid: u32) {}
    /// Pediram para parar?
    fn parou(&self) -> bool {
        false
    }
    /// Uma linha de progresso, para a tela.
    fn conta(&self, _linha: String) {}
}

/// Ninguém acompanha (os comandos curtos do Git, os testes).
pub struct Mudo;

impl Andamento for Mudo {}

/// O valor de um segredo nunca chega à tela: vira ‹NOME› antes de a linha sair.
pub struct Mascarado<'a> {
    pub dentro: &'a dyn Andamento,
    pub vars: &'a [Variavel],
}

impl Andamento for Mascarado<'_> {
    fn iniciou(&self, pid: u32) {
        self.dentro.iniciou(pid);
    }
    fn parou(&self) -> bool {
        self.dentro.parou()
    }
    fn conta(&self, linha: String) {
        self.dentro.conta(ambiente::mascarar(&linha, self.vars));
    }
}

/// Guarda os últimos passos que o agente mostrou: se ele parar no meio, a próxima
/// execução continua dali.
pub struct Passos<'a> {
    dentro: &'a dyn Andamento,
    ultimos: RefCell<VecDeque<String>>,
}

impl<'a> Passos<'a> {
    const GUARDA: usize = 12;

    pub fn de(dentro: &'a dyn Andamento) -> Self {
        Passos { dentro, ultimos: RefCell::default() }
    }

    /// Conta na tela algo que não é um passo do agente.
    pub fn so_mostra(&self, linha: String) {
        self.dentro.conta(linha);
    }

    pub fn ultimos(&self) -> Vec<String> {
        self.ultimos.borrow().iter().cloned().collect()
    }
}

impl Andamento for Passos<'_> {
    fn iniciou(&self, pid: u32) {
        self.dentro.iniciou(pid);
    }
    fn parou(&self) -> bool {
        self.dentro.parou()
    }
    fn conta(&self, linha: String) {
        let mut ultimos = self.ultimos.borrow_mut();
        if ultimos.len() == Self::GUARDA {
            ultimos.pop_front();
        }
        ultimos.push_back(linha.chars().take(200).collect::<String>().replace('\n', " "));
        self.dentro.conta(linha);
    }
}

/// Nos testes: anota as linhas e para quando `parar` mandar.
#[cfg(test)]
#[derive(Default)]
pub struct Gravador {
    pub linhas: RefCell<Vec<String>>,
    pub parar: std::cell::Cell<bool>,
    /// Para sozinho na linha que começa assim.
    pub para_em: Option<&'static str>,
}

#[cfg(test)]
impl Gravador {
    /// Quem pediu para parar antes de começar.
    pub fn parado() -> Self {
        Gravador { parar: true.into(), ..Default::default() }
    }
}

#[cfg(test)]
impl Andamento for Gravador {
    fn parou(&self) -> bool {
        self.parar.get()
    }
    fn conta(&self, linha: String) {
        println!("· {linha}");
        self.parar.set(self.parar.get() || self.para_em.is_some_and(|p| linha.starts_with(p)));
        self.linhas.borrow_mut().push(linha);
    }
}
