//! O idioma escolhido (Aparência) do lado do Rust.
//!
//! A tela traduz sozinha (src/i18n.ts). O Rust precisa do idioma para duas
//! coisas só:
//! - pedir aos agentes de IA que escrevam as respostas nele (`linha_do_prompt`);
//! - traduzir o resumo que os widgets do Android pedem (`traduzir`), porque lá
//!   não há JavaScript. Usa os mesmos dicionários da tela (ui/i18n/<idioma>.json)
//!   e a mesma regra: a frase inteira, ou um modelo com marcadores como
//!   "Nota {0}, mínima {1}.".

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Idioma {
    #[default]
    Pt,
    En,
    Es,
    De,
}

impl Idioma {
    /// "en" → Idioma::En (o resto vira português).
    pub fn do_codigo(codigo: &str) -> Idioma {
        match codigo.get(..2).unwrap_or("").to_ascii_lowercase().as_str() {
            "en" => Idioma::En,
            "es" => Idioma::Es,
            "de" => Idioma::De,
            _ => Idioma::Pt,
        }
    }

    fn nome_em_portugues(self) -> &'static str {
        match self {
            Idioma::Pt => "português",
            Idioma::En => "inglês",
            Idioma::Es => "espanhol",
            Idioma::De => "alemão",
        }
    }

    fn dicionario_json(self) -> &'static str {
        match self {
            Idioma::Pt => "{}",
            Idioma::En => include_str!("../../ui/i18n/en.json"),
            Idioma::Es => include_str!("../../ui/i18n/es.json"),
            Idioma::De => include_str!("../../ui/i18n/de.json"),
        }
    }
}

static ATUAL: Mutex<Idioma> = Mutex::new(Idioma::Pt);

/// O idioma da Aparência (main.rs define ao abrir; comandos.rs quando muda).
pub fn definir(idioma: Idioma) {
    *ATUAL.lock().unwrap_or_else(|e| e.into_inner()) = idioma;
}

pub fn atual() -> Idioma {
    *ATUAL.lock().unwrap_or_else(|e| e.into_inner())
}

/// A linha que vai no fim do prompt de sistema quando o idioma não é português.
/// As skills e as regras continuam em português; só as respostas mudam.
pub fn linha_do_prompt() -> String {
    match atual() {
        Idioma::Pt => String::new(),
        idioma => format!(
            "## Idioma das respostas\n\nEscreva todo o texto livre da resposta (spec, plano, achados, evidências, resumos, motivos) e o que você pensa em voz alta em {}. Os nomes de campos do JSON, os ids (CA-01, R1-02) e os nomes de etapas continuam como estão.",
            idioma.nome_em_portugues()
        ),
    }
}

// --- Tradução de textos prontos (para os widgets do Android) ---------------------

/// Um modelo com marcadores: as partes fixas e os nomes dos marcadores.
struct Modelo {
    partes: Vec<String>,
    nomes: Vec<String>,
    destino: String,
}

struct Dicionario {
    exatos: HashMap<String, String>,
    modelos: Vec<Modelo>,
}

fn carregar(idioma: Idioma) -> Dicionario {
    let mapa: HashMap<String, String> = serde_json::from_str(idioma.dicionario_json()).unwrap_or_default();
    let mut modelos = Vec::new();
    for (chave, destino) in &mapa {
        if !chave.contains('{') {
            continue;
        }
        let (mut partes, mut nomes) = (vec![String::new()], Vec::new());
        let mut resto = chave.as_str();
        while let Some(ini) = resto.find('{') {
            let Some(fim) = resto[ini..].find('}') else { break };
            let nome = &resto[ini + 1..ini + fim];
            if nome.is_empty() || !nome.chars().all(|c| c.is_alphanumeric() || c == '_') {
                break;
            }
            partes.last_mut().unwrap().push_str(&resto[..ini]);
            nomes.push(nome.to_string());
            partes.push(String::new());
            resto = &resto[ini + fim + 1..];
        }
        partes.last_mut().unwrap().push_str(resto);
        if !nomes.is_empty() {
            modelos.push(Modelo { partes, nomes, destino: destino.clone() });
        }
    }
    // Os mais específicos (mais texto fixo) primeiro.
    modelos.sort_by_key(|m| std::cmp::Reverse(m.partes.iter().map(String::len).sum::<usize>()));
    Dicionario { exatos: mapa, modelos }
}

fn dicionario(idioma: Idioma) -> &'static Dicionario {
    static CACHE: OnceLock<Mutex<HashMap<Idioma, &'static Dicionario>>> = OnceLock::new();
    let mut cache = CACHE.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    cache.entry(idioma).or_insert_with(|| Box::leak(Box::new(carregar(idioma))))
}

/// Encaixa o texto no modelo: as partes fixas na ordem, o que sobra entre elas
/// vira os valores (como `([\s\S]*?)` de uma expressão regular).
fn encaixar(texto: &str, partes: &[String]) -> Option<Vec<String>> {
    let mut resto = texto.strip_prefix(partes[0].as_str())?;
    let mut valores = Vec::new();
    for (i, parte) in partes.iter().enumerate().skip(1) {
        if i == partes.len() - 1 {
            if parte.is_empty() {
                valores.push(resto.to_string());
                return Some(valores);
            }
            let valor = resto.strip_suffix(parte.as_str())?;
            valores.push(valor.to_string());
            return Some(valores);
        }
        let fim = if parte.is_empty() { 0 } else { resto.find(parte.as_str())? };
        valores.push(resto[..fim].to_string());
        resto = &resto[fim + parte.len()..];
    }
    Some(valores)
}

/// Traduz um texto pronto (em português) para o idioma pedido.
pub fn traduzir(texto: &str, idioma: Idioma) -> String {
    if idioma == Idioma::Pt || texto.is_empty() {
        return texto.to_string();
    }
    let d = dicionario(idioma);
    if let Some(exato) = d.exatos.get(texto) {
        return exato.clone();
    }
    for m in &d.modelos {
        if let Some(valores) = encaixar(texto, &m.partes) {
            let mut saida = m.destino.clone();
            for (nome, valor) in m.nomes.iter().zip(valores) {
                saida = saida.replace(&format!("{{{nome}}}"), &traduzir(&valor, idioma));
            }
            return saida;
        }
    }
    texto.to_string()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn encaixa_modelos_com_marcadores() {
        let partes = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(encaixar("Nota 6.5, mínima 7.0.", &partes(&["Nota ", ", mínima ", "."])), Some(vec!["6.5".into(), "7.0".into()]));
        assert_eq!(encaixar("Revisar → QA.", &partes(&["", " → ", "."])), Some(vec!["Revisar".into(), "QA".into()]));
        assert_eq!(encaixar("outra coisa", &partes(&["Nota ", "."])), None);
        assert_eq!(Idioma::do_codigo("en-US"), Idioma::En);
        assert_eq!(Idioma::do_codigo("pt-BR"), Idioma::Pt);
        assert_eq!(traduzir("qualquer", Idioma::Pt), "qualquer");
    }
}
