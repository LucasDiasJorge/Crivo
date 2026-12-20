//! Processos externos (o `claude` e o comando de teste): uma execução por vez,
//! sem janela de console piscando, e com botão de parar.
//!
//! O padrão usado aqui é o **RAII** do Rust: `reservar()` devolve uma `Reserva`,
//! e quando ela sai de escopo (fim da função, erro, `?`, panic) o `Drop` libera a
//! vaga sozinho. Não existe "esqueci de liberar".

use std::process::Command;
use std::sync::Mutex;

use crate::erro::Resultado;
use crate::regra;

/// Estado global (registrado em `main.rs` com `.manage(...)`).
#[derive(Default)]
pub struct ProcessoAtual {
    interno: Mutex<Interno>,
}

#[derive(Default)]
struct Interno {
    ocupado: bool,
    /// Id do processo (PID) em andamento, para poder parar.
    pid: Option<u32>,
    /// Pediram para parar. Quem espera sem processo (o chat do VS Code) confere isto.
    cancelado: bool,
    descricao: String,
}

/// Prova de que esta execução tem a vaga. Liberada no `Drop`.
pub struct Reserva<'a> {
    dono: &'a ProcessoAtual,
}

impl ProcessoAtual {
    /// Pega a vaga, ou devolve erro se já há algo rodando.
    pub fn reservar(&self, descricao: &str) -> Resultado<Reserva<'_>> {
        // `lock()` só falha se outra thread entrou em pânico segurando o Mutex.
        // Nesse caso o dado ainda serve, então seguimos com `into_inner`.
        let mut i = self.interno.lock().unwrap_or_else(|e| e.into_inner());
        if i.ocupado {
            return Err(regra!("Já há uma execução em andamento ({}). Espere terminar ou clique em Parar.", i.descricao));
        }
        i.ocupado = true;
        i.pid = None;
        i.cancelado = false;
        i.descricao = descricao.to_string();
        Ok(Reserva { dono: self })
    }

    /// Há algo rodando? (O celular confere antes de pedir, para recusar na hora.)
    pub fn ocupado(&self) -> Option<String> {
        let i = self.interno.lock().unwrap_or_else(|e| e.into_inner());
        i.ocupado.then(|| i.descricao.clone())
    }

    /// Para o processo em andamento (e os filhos dele). `true` se havia algo.
    pub fn parar(&self) -> bool {
        let (pid, ocupado) = {
            let mut i = self.interno.lock().unwrap_or_else(|e| e.into_inner());
            i.cancelado = true;
            (i.pid, i.ocupado)
        };
        if let Some(pid) = pid {
            matar_arvore(pid);
        }
        ocupado
    }
}

impl Reserva<'_> {
    /// Pediram para parar? (Para quem espera sem um processo para matar.)
    pub fn cancelado(&self) -> bool {
        self.dono.interno.lock().unwrap_or_else(|e| e.into_inner()).cancelado
    }

    /// Anota o PID assim que o processo nasce (para o "Parar" funcionar).
    pub fn definir_pid(&self, pid: u32) {
        self.dono.interno.lock().unwrap_or_else(|e| e.into_inner()).pid = Some(pid);
    }
}

impl Drop for Reserva<'_> {
    fn drop(&mut self) {
        let mut i = self.dono.interno.lock().unwrap_or_else(|e| e.into_inner());
        i.ocupado = false;
        i.pid = None;
        i.descricao.clear();
    }
}

/// No Windows, um app de janela que roda um programa de console faz aparecer
/// uma janela preta. Esta flag (`CREATE_NO_WINDOW`) impede isso.
pub fn sem_janela(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Encerra o processo e tudo o que ele abriu (o Claude pode ter rodado testes).
pub fn matar_arvore(pid: u32) {
    #[cfg(windows)]
    let mut cmd = {
        let mut c = Command::new("taskkill");
        c.args(["/PID", &pid.to_string(), "/T", "/F"]);
        c
    };
    #[cfg(not(windows))]
    let mut cmd = {
        let mut c = Command::new("kill");
        c.args(["-TERM", &pid.to_string()]);
        c
    };
    // Se falhar (o processo já terminou), não há o que fazer. A saída do
    // taskkill ("ÊXITO: o processo…") não interessa a ninguém.
    let _ = sem_janela(&mut cmd).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn segunda_reserva_falha_ate_a_primeira_sair_de_escopo() {
        let p = ProcessoAtual::default();
        {
            let _r = p.reservar("QA").unwrap();
            assert!(p.reservar("Revisor").is_err());
        } // _r sai de escopo aqui: Drop libera
        assert!(p.reservar("Revisor").is_ok());
    }
}
