//! Tentar de novo sozinho quando o problema passa com o tempo: a rede caiu, o serviço
//! está sobrecarregado ou o limite de uso acabou. Um erro de verdade (modelo que não
//! existe, login, resposta fora do formato) não é repetido: só gastaria de novo.

use std::time::{Duration, Instant};

/// Mais que isto, não vale segurar o app: quem decide é você.
const ESPERA_MAXIMA: Duration = Duration::from_secs(60 * 60);

/// O máximo de tentativas que dá para configurar.
pub const MAXIMO: u32 = 5;

/// Por que vale tentar de novo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motivo {
    Rede,
    Sobrecarga,
    /// O limite de uso, com a hora em que ele volta (segundos desde 1970), se a
    /// ferramenta disse.
    Limite(Option<i64>),
}

impl Motivo {
    pub fn texto(self) -> &'static str {
        match self {
            Motivo::Rede => "A conexão caiu",
            Motivo::Sobrecarga => "O serviço está sobrecarregado",
            Motivo::Limite(_) => "O limite de uso acabou",
        }
    }
}

const REDE: &[&str] = &[
    "econnreset", "econnrefused", "etimedout", "enotfound", "eai_again", "enetunreach", "epipe", "socket hang up", "fetch failed", "network error", "connection error",
    "connection reset", "connection closed", "connection refused", "request timed out", "unable to connect", "getaddrinfo",
];
const SOBRECARGA: &[&str] = &["overloaded", "api error: 529", "api error: 503", "api error: 502", "api error: 504", "api error: 500", "service unavailable", "bad gateway"];
const LIMITE: &[&str] = &["usage limit", "rate limit", "rate_limit", "api error: 429", "too many requests", "hit your limit", "limit reached"];

/// O erro passa com o tempo? `None` = não adianta tentar de novo.
pub fn motivo(erro: &str) -> Option<Motivo> {
    let e = erro.to_lowercase();
    let tem = |lista: &[&str]| lista.iter().any(|t| e.contains(t));
    if tem(LIMITE) {
        return Some(Motivo::Limite(volta_em(&e)));
    }
    if tem(SOBRECARGA) {
        return Some(Motivo::Sobrecarga);
    }
    tem(REDE).then_some(Motivo::Rede)
}

/// "… usage limit reached|1767225600": o Claude Code manda a hora depois da barra.
fn volta_em(erro: &str) -> Option<i64> {
    let depois = erro.rsplit_once('|')?.1.trim_start();
    let digitos: String = depois.chars().take_while(char::is_ascii_digit).collect();
    (digitos.len() == 10).then(|| digitos.parse().ok()).flatten()
}

/// Quanto esperar antes da tentativa `n` (a partir de 1), com o relógio em `agora`
/// (segundos desde 1970). `None` = falta demais: melhor parar e avisar.
pub fn espera(motivo: Motivo, n: u32, agora: i64) -> Option<Duration> {
    let segundos: u64 = match motivo {
        Motivo::Rede => 15 * 4u64.pow(n.min(4) - 1),
        Motivo::Sobrecarga => 30 * 3u64.pow(n.min(4) - 1),
        // Uma folga: na hora exata, o limite pode ainda não ter voltado.
        Motivo::Limite(Some(volta)) => (volta - agora).max(0) as u64 + 30,
        Motivo::Limite(None) => 300 * u64::from(n.min(6)),
    };
    let espera = Duration::from_secs(segundos);
    (espera <= ESPERA_MAXIMA).then_some(espera)
}

/// Espera, a não ser que você pare. Devolve se esperou até o fim.
pub fn esperar(quanto: Duration, deve_parar: &dyn Fn() -> bool) -> bool {
    let inicio = Instant::now();
    while inicio.elapsed() < quanto {
        if deve_parar() {
            return false;
        }
        std::thread::sleep(Duration::from_millis(200).min(quanto));
    }
    !deve_parar()
}

/// "45 s", "5 min".
pub fn por_extenso(d: Duration) -> String {
    let s = d.as_secs();
    if s < 90 {
        format!("{s} s")
    } else {
        format!("{} min", s.div_ceil(60))
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_repete_o_que_passa_com_o_tempo() {
        assert_eq!(motivo("API Error: Connection error. (ECONNRESET)"), Some(Motivo::Rede));
        assert_eq!(motivo("API Error: 529 {\"type\":\"overloaded_error\"}"), Some(Motivo::Sobrecarga));
        assert_eq!(motivo("Claude AI usage limit reached|1767225600"), Some(Motivo::Limite(Some(1_767_225_600))));
        assert_eq!(motivo("API Error: 429 rate_limit_error"), Some(Motivo::Limite(None)));
        for definitivo in ["Invalid API key", "model not found", "a resposta não veio no formato pedido", "API Error: 400 invalid_request_error", ""] {
            assert_eq!(motivo(definitivo), None, "{definitivo}");
        }
    }

    #[test]
    fn espera_mais_a_cada_vez_e_nunca_alem_de_uma_hora() {
        let s = |m, n| espera(m, n, 1_000).map(|d| d.as_secs());
        assert!(s(Motivo::Rede, 1) < s(Motivo::Rede, 2));
        assert_eq!(s(Motivo::Limite(Some(1_600)), 1), Some(630));
        assert_eq!(s(Motivo::Limite(Some(900)), 1), Some(30));
        assert_eq!(s(Motivo::Limite(Some(1_000 + 5 * 3600)), 1), None);
        for n in 1..=MAXIMO {
            assert!(s(Motivo::Rede, n).is_some() && s(Motivo::Sobrecarga, n).is_some() && s(Motivo::Limite(None), n).is_some());
        }
    }

    #[test]
    fn parar_interrompe_a_espera() {
        assert!(!esperar(Duration::from_secs(60), &|| true));
        assert!(esperar(Duration::from_millis(1), &|| false));
    }
}
