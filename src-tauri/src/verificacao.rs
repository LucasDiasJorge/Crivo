//! Roda o comando de teste do projeto (`cargo test`, `npm test`…).
//!
//! É o gate da etapa Implementar: prova local, sem IA e sem custo, de que o
//! código compila e os testes passam.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Instant;

use crate::erro::Resultado;
use crate::modelo::{agora, Verificacao};
use crate::processo::{ler_tudo, sem_janela};
use crate::regra;

/// Quantos caracteres do fim da saída guardamos (o erro costuma estar no fim).
const MAX_SAIDA: usize = 6_000;

/// Roda `comando` no shell do sistema, dentro da pasta do projeto.
/// `ambiente`: as variáveis do `.memoria/ambiente` (os testes podem precisar de `$BASE_URL`).
pub fn rodar(pasta: &Path, comando: &str, ambiente: &[(String, String)], ao_iniciar: impl FnOnce(u32)) -> Resultado<Verificacao> {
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
    cmd.current_dir(pasta).envs(ambiente.iter().map(|(k, v)| (k.as_str(), v.as_str()))).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());

    let inicio = Instant::now();
    let mut filho = sem_janela(&mut cmd).spawn().map_err(|e| regra!("Não consegui rodar `{comando}`: {e}"))?;
    ao_iniciar(filho.id());

    // Lê stdout e stderr em paralelo (mesmo motivo de claude.rs: não travar).
    let err = filho.stderr.take();
    let leitor_erro = std::thread::spawn(move || err.map(ler_tudo).unwrap_or_default());
    let mut saida = String::new();
    if let Some(mut out) = filho.stdout.take() {
        // Saída que não é UTF-8 válido não deve derrubar a verificação.
        let mut bytes = Vec::new();
        out.read_to_end(&mut bytes)?;
        saida = String::from_utf8_lossy(&bytes).into_owned();
    }
    let status = filho.wait()?;
    let erros = leitor_erro.join().unwrap_or_default();

    let tudo = if erros.trim().is_empty() { saida } else { format!("{saida}\n{erros}") };
    Ok(Verificacao {
        comando: comando.to_string(),
        ok: status.success(),
        codigo_saida: status.code(),
        saida: final_do_texto(&tudo, MAX_SAIDA),
        em: agora(),
        duracao_ms: inicio.elapsed().as_millis() as u64,
    })
}

/// Os últimos `max` caracteres.
fn final_do_texto(texto: &str, max: usize) -> String {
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

    #[test]
    fn comando_que_passa_e_que_falha() {
        let ok = rodar(Path::new("."), "echo tudo certo", &[], |_| {}).unwrap();
        assert!(ok.ok);
        assert!(ok.saida.contains("tudo certo"));
        let falha = rodar(Path::new("."), "exit 3", &[], |_| {}).unwrap();
        assert!(!falha.ok);
        assert_eq!(falha.codigo_saida, Some(3));
    }

    #[cfg(not(windows))]
    #[test]
    fn erro_que_nao_e_utf8_aparece_na_saida() {
        let falha = rodar(Path::new("."), r"printf 'n\343o achei\nteste quebrou\n' >&2; exit 1", &[], |_| {}).unwrap();
        assert!(falha.saida.contains("n\u{FFFD}o achei\nteste quebrou"), "{}", falha.saida);
    }

    #[test]
    fn guarda_so_o_fim() {
        assert_eq!(final_do_texto("abcdef", 3), "…def");
    }
}
