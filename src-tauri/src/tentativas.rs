//! Tentar de novo sozinho quando o problema passa com o tempo: a rede caiu, o serviço
//! está sobrecarregado, o limite de uso acabou ou o filtro de conteúdo do serviço barrou a
//! resposta (o modelo não escreve duas vezes a mesma coisa). Um erro de verdade (modelo que não
//! existe, login, resposta fora do formato) não é repetido: só gastaria de novo.

use std::time::{Duration, Instant};

use crate::andamento::{Andamento, Passos};
use crate::erro::Resultado;
use crate::ferramentas::{Pedido, Saida};
use crate::modelo::Interrompida;
use crate::prompts::{self, Acao};

/// Mais que isto, não vale segurar o app: quem decide é você.
const ESPERA_MAXIMA: Duration = Duration::from_secs(60 * 60);

/// O máximo de tentativas que dá para configurar.
pub const MAXIMO: u32 = 5;

/// Por que vale tentar de novo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Motivo {
    Rede,
    Sobrecarga,
    /// O limite de uso, com a hora em que ele volta (segundos desde 1970), se a
    /// ferramenta disse.
    Limite(Option<i64>),
    /// O filtro de conteúdo do serviço barrou o que o modelo escreveu.
    Filtro,
}

impl Motivo {
    fn texto(self) -> &'static str {
        match self {
            Motivo::Rede => "A conexão caiu",
            Motivo::Sobrecarga => "O serviço está sobrecarregado",
            Motivo::Limite(_) => "O limite de uso acabou",
            Motivo::Filtro => "O filtro de conteúdo do serviço de IA barrou a resposta",
        }
    }
}

const REDE: &[&str] = &[
    "econnreset", "econnrefused", "etimedout", "enotfound", "eai_again", "enetunreach", "epipe", "socket hang up", "fetch failed", "network error", "connection error",
    "connection reset", "connection closed", "connection refused", "request timed out", "unable to connect", "getaddrinfo",
];
const SOBRECARGA: &[&str] = &["overloaded", "api error: 529", "api error: 503", "api error: 502", "api error: 504", "api error: 500", "service unavailable", "bad gateway"];
const LIMITE: &[&str] = &["usage limit", "rate limit", "rate_limit", "api error: 429", "too many requests", "hit your limit", "limit reached"];

const FILTRO: &[&str] = &["blocked by content filter", "blocked by our content filter", "blocked by the content filter"];

/// O que muda no pedido depois do filtro: repetir tudo igual tende a dar no mesmo. Ele barra
/// mais quem copia texto alheio ou narra o próprio raciocínio.
const DEPOIS_DO_FILTRO: &str = "\n\n## A resposta anterior foi barrada\n\nO filtro de conteúdo do serviço barrou a sua resposta anterior a este mesmo pedido. Desta vez, não narre o que está pensando enquanto trabalha, não copie trechos longos de arquivos (cite o caminho) e entregue só o JSON, com textos curtos e nas suas palavras.\n";

/// O filtro barrou? O Copilot não dá erro: a resposta inteira é o aviso dele.
pub fn barrada(s: &Saida) -> bool {
    s.estruturado.is_none() && [&s.erro, &s.texto].iter().any(|t| motivo(t) == Some(Motivo::Filtro))
}

/// O erro passa com o tempo? `None` = não adianta tentar de novo.
fn motivo(erro: &str) -> Option<Motivo> {
    let e = erro.to_lowercase();
    let tem = |lista: &[&str]| lista.iter().any(|t| e.contains(t));
    if tem(FILTRO) {
        return Some(Motivo::Filtro);
    }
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

/// Até onde insistir num pedido.
pub struct Politica<'a> {
    pub vezes: u32,
    pub passou_do_teto: &'a dyn Fn(f64) -> bool,
    /// A ação, se o agente mexe no código e a próxima tentativa deve continuar dali.
    pub retomar: Option<Acao>,
}

/// Roda o pedido e, se ele cair por algo que passa com o tempo, espera e tenta de novo.
/// O que as tentativas que falharam gastaram entra na conta.
pub fn repetir(politica: &Politica, pedido: Pedido, passos: &Passos, rodar: impl Fn(Pedido) -> Resultado<Saida>) -> Resultado<Saida> {
    let mut perdido = Saida::default();
    let mut n = 0;
    let mut filtrada = false;
    loop {
        let mut desta_vez = pedido.clone();
        if filtrada {
            desta_vez.mensagem.push_str(DEPOIS_DO_FILTRO);
        }
        if let (Some(acao), 1..) = (politica.retomar, n) {
            let i = Interrompida { acao: acao.id().into(), motivo: if filtrada { "a resposta foi barrada" } else { "a conexão com o serviço caiu" }.into(), passos: passos.ultimos(), ..Default::default() };
            desta_vez.mensagem.push_str(&format!("\n{}", prompts::bloco_interrompida(&i)));
        }
        let resultado = rodar(desta_vez).map(|s| s.somada_a(&perdido));
        let erro = match &resultado {
            Ok(s) if s.ok && !barrada(s) => return resultado,
            Ok(s) => format!("{}\n{}", s.erro, s.texto),
            Err(e) => e.to_string(),
        };
        let Some(motivo) = motivo(&erro) else { return resultado };
        filtrada = motivo == Motivo::Filtro;
        n += 1;
        if n > politica.vezes.min(MAXIMO) || passos.parou() {
            return resultado;
        }
        if let Ok(s) = &resultado {
            perdido = s.clone();
        }
        if (politica.passou_do_teto)(perdido.custo_usd) {
            return resultado;
        }
        let Some(quanto) = espera(motivo, n, chrono::Local::now().timestamp()) else {
            passos.so_mostra(format!("{}. Falta mais de uma hora para voltar: peça de novo depois.", motivo.texto()));
            return resultado;
        };
        passos.so_mostra(format!("{}. Tento de novo em {} ({n} de {}).", motivo.texto(), por_extenso(quanto), politica.vezes));
        // Os testes não esperam de verdade.
        if !esperar(if cfg!(test) { Duration::from_millis(1) } else { quanto }, passos) {
            return resultado;
        }
        passos.so_mostra("Tentando de novo.".into());
    }
}

/// Quanto esperar antes da tentativa `n` (a partir de 1), com o relógio em `agora`
/// (segundos desde 1970). `None` = falta demais: melhor parar e avisar.
fn espera(motivo: Motivo, n: u32, agora: i64) -> Option<Duration> {
    let segundos: u64 = match motivo {
        Motivo::Rede => 15 * 4u64.pow(n.min(4) - 1),
        Motivo::Sobrecarga => 30 * 3u64.pow(n.min(4) - 1),
        // Uma folga: na hora exata, o limite pode ainda não ter voltado.
        Motivo::Filtro => 5,
        Motivo::Limite(Some(volta)) => (volta - agora).max(0) as u64 + 30,
        Motivo::Limite(None) => 300 * u64::from(n.min(6)),
    };
    let espera = Duration::from_secs(segundos);
    (espera <= ESPERA_MAXIMA).then_some(espera)
}

/// Espera, a não ser que você pare. Devolve se esperou até o fim.
fn esperar(quanto: Duration, andamento: &dyn Andamento) -> bool {
    let inicio = Instant::now();
    while inicio.elapsed() < quanto {
        if andamento.parou() {
            return false;
        }
        std::thread::sleep(Duration::from_millis(200).min(quanto));
    }
    !andamento.parou()
}

/// "45 s", "5 min".
fn por_extenso(d: Duration) -> String {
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
    use crate::andamento::Gravador;

    #[test]
    fn so_repete_o_que_passa_com_o_tempo() {
        assert_eq!(motivo("API Error: Connection error. (ECONNRESET)"), Some(Motivo::Rede));
        assert_eq!(motivo("API Error: 529 {\"type\":\"overloaded_error\"}"), Some(Motivo::Sobrecarga));
        assert_eq!(motivo("Claude AI usage limit reached|1767225600"), Some(Motivo::Limite(Some(1_767_225_600))));
        assert_eq!(motivo("API Error: 429 rate_limit_error"), Some(Motivo::Limite(None)));
        for aviso in ["The model returned no content because the response was blocked by content filtering.", "API Error: 400 Output blocked by content filtering policy"] {
            assert_eq!(motivo(aviso), Some(Motivo::Filtro), "{aviso}");
        }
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
        assert!(esperar(Duration::from_millis(1), &Gravador::default()));
        assert!(!esperar(Duration::from_secs(60), &Gravador::parado()));
    }
}
