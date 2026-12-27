//! Roda o comando de teste do projeto (`cargo test`, `npm test`…).
//!
//! É a prova local, sem IA e sem custo, de que o código compila e os testes passam.
//! O app roda depois de cada trabalho do Desenvolvedor, e o gate cobra do Implementar
//! ao QA (`gates::gate_verificacao`).

use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::andamento::Andamento;
use crate::erro::Resultado;
use crate::modelo::{agora, Verificacao};
use crate::processo::{ler_tudo, matar_arvore, sem_janela};
use crate::regra;

/// Quantos caracteres do fim da saída guardamos (o erro costuma estar no fim).
const MAX_SAIDA: usize = 6_000;

/// Roda `comando` no shell do sistema, dentro da pasta do projeto.
/// `ambiente`: as variáveis do `.memoria/ambiente` (os testes podem precisar de `$BASE_URL`).
pub fn rodar(pasta: &Path, comando: &str, ambiente: &[(String, String)], andamento: &dyn Andamento) -> Resultado<Verificacao> {
    if comando.trim().is_empty() {
        return Err(regra!("Configure o comando de teste do projeto primeiro."));
    }
    // O shell interpreta o comando (pode ter `&&`, variáveis…).
    let mut cmd = if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.args(["/C", comando]);
        c
    } else {
        let mut c = Command::new("sh");
        c.args(["-c", comando]);
        c
    };
    cmd.current_dir(pasta).envs(ambiente.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    rodar_processo(cmd, comando, None, andamento)
}

/// Roda um processo até o fim e junta a saída. `nome`: como ele aparece para o dev.
/// `limite`: passou disso, é encerrado (fica sem código de saída, e a saída diz por quê).
pub fn rodar_processo(mut cmd: Command, nome: &str, limite: Option<Duration>, andamento: &dyn Andamento) -> Resultado<Verificacao> {
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let inicio = Instant::now();
    let mut filho = sem_janela(&mut cmd).spawn().map_err(|e| regra!("Não consegui rodar `{nome}`: {e}"))?;
    andamento.iniciou(filho.id());

    // Lê stdout e stderr em paralelo (mesmo motivo de claude.rs: não travar).
    let leitor = |fluxo: Option<Box<dyn std::io::Read + Send>>| {
        let (manda, recebe) = mpsc::channel();
        std::thread::spawn(move || manda.send(fluxo.map(ler_tudo).unwrap_or_default()));
        recebe
    };
    let saida = leitor(filho.stdout.take().map(|s| Box::new(s) as _));
    let erros = leitor(filho.stderr.take().map(|s| Box::new(s) as _));

    let mut estourou = false;
    if let Some(limite) = limite {
        while filho.try_wait()?.is_none() {
            if inicio.elapsed() > limite {
                estourou = true;
                matar_arvore(filho.id());
                let _ = filho.kill();
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    let status = filho.wait()?;
    // Encerrado à força, algo que ele abriu pode seguir vivo e segurar a saída:
    // não espera por ela para sempre.
    let receber = |r: mpsc::Receiver<String>| if estourou { r.recv_timeout(Duration::from_secs(2)).unwrap_or_default() } else { r.recv().unwrap_or_default() };
    let (saida, erros) = (receber(saida), receber(erros));

    let mut tudo = if erros.trim().is_empty() { saida } else { format!("{saida}\n{erros}") };
    if estourou {
        tudo.push_str(&format!("\nPassou do limite de {} s e foi encerrado.", limite.unwrap_or_default().as_secs()));
    }
    Ok(Verificacao {
        comando: nome.to_string(),
        ok: status.success() && !estourou,
        codigo_saida: if estourou { None } else { status.code() },
        saida: final_do_texto(&tudo, MAX_SAIDA),
        em: agora(),
        duracao_ms: inicio.elapsed().as_millis() as u64,
        ..Default::default()
    })
}

/// Os últimos `max` caracteres.
pub fn final_do_texto(texto: &str, max: usize) -> String {
    let n = texto.chars().count();
    if n <= max {
        return texto.trim().to_string();
    }
    let resto: String = texto.chars().skip(n - max).collect();
    format!("…{}", resto.trim())
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::andamento::Mudo;

    #[test]
    fn comando_que_passa_e_que_falha() {
        let ok = rodar(Path::new("."), "echo tudo certo", &[], &Mudo).unwrap();
        assert!(ok.ok);
        assert!(ok.saida.contains("tudo certo"));
        let falha = rodar(Path::new("."), "exit 3", &[], &Mudo).unwrap();
        assert!(!falha.ok);
        assert_eq!(falha.codigo_saida, Some(3));
    }

    #[cfg(not(windows))]
    #[test]
    fn erro_que_nao_e_utf8_aparece_na_saida() {
        let falha = rodar(Path::new("."), r"printf 'n\343o achei\nteste quebrou\n' >&2; exit 1", &[], &Mudo).unwrap();
        assert!(falha.saida.contains("n\u{FFFD}o achei\nteste quebrou"), "{}", falha.saida);
    }

    #[cfg(not(windows))]
    #[test]
    fn processo_que_passa_do_limite_e_encerrado() {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "echo comecou; sleep 30"]);
        let v = rodar_processo(cmd, "lento", Some(Duration::from_millis(300)), &Mudo).unwrap();
        assert!(!v.ok && v.codigo_saida.is_none() && v.duracao_ms < 10_000);
        assert!(v.saida.contains("foi encerrado"), "{}", v.saida);
    }

    #[test]
    fn guarda_so_o_fim() {
        assert_eq!(final_do_texto("abcdef", 3), "…def");
    }
}
