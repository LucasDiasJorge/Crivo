//! Especificar: a spec é clara e testável?

use super::{aviso, bloqueia, criterios_com, juntar, Checagem};
use crate::spec::{self, Spec};

/// Palavras que deixam um critério impossível de testar. Use números e fatos.
const TERMOS_VAGOS: &[&str] = &[
    "rapido", "facil", "intuitivo", "adequado", "amigavel", "otimizado", "melhor",
    "bonito", "simples", "etc", "e afins", "user-friendly", "eficiente", "robusto",
];

/// Um critério testável diz o que se observa: "então…", "deve…".
const DIZEM_O_RESULTADO: &[&str] = &["entao", "deve", "retorna", "exibe", "mostra"];

/// Mais critérios que isto, e a task já não é pequena.
const CRITERIOS_DE_UMA_PEQUENA: usize = 3;

pub(super) fn gate_especificar(spec: &Spec, pequena: bool) -> Vec<Checagem> {
    let total = spec.criterios.len();
    let vazios = criterios_com(spec, |k| k.texto.len() < 10);
    let mut ids: Vec<&str> = spec.criterios.iter().map(|k| k.id.as_str()).collect();
    ids.sort_unstable();
    let repetidos = juntar(ids.windows(2).filter(|par| par[0] == par[1]).map(|par| par[0]));
    let sem_resultado = criterios_com(spec, |k| {
        let t = spec::normalizar(&k.texto);
        !DIZEM_O_RESULTADO.iter().any(|d| t.contains(d))
    });
    let vagos = juntar(spec.criterios.iter().filter_map(|k| {
        let t = spec::normalizar(&k.texto);
        TERMOS_VAGOS.iter().find(|v| contem_palavra(&t, v)).map(|v| format!("{} (\"{v}\")", k.id))
    }));
    let perguntas = spec.perguntas_abertas.len();
    let mut c = vec![
        bloqueia("Objetivo escrito", !spec.texto_da_secao(spec::OBJETIVO).is_empty(), "Preencha `## Objetivo`: o problema e o resultado esperado."),
        bloqueia("Ao menos um critério de aceite", total > 0, "Escreva critérios em `## Critérios de aceite`, no formato `- CA-01: Dado…, quando…, então…`."),
        bloqueia("Todo critério tem texto", vazios.is_empty(), format!("Sem texto suficiente: {vazios}.")),
        bloqueia("Ids de critério únicos", repetidos.is_empty(), format!("Repetidos: {repetidos}.")),
        aviso("Critérios dizem o resultado esperado", sem_resultado.is_empty(), format!("Sem \"então…\" claro: {sem_resultado}. Diga o que se observa quando funciona.")),
        aviso("Sem termos vagos nos critérios", vagos.is_empty(), format!("{vagos}: troque por algo medível.")),
        bloqueia("Nenhuma pergunta em aberto", perguntas == 0, format!("{perguntas} pergunta(s) sem resposta em `## Perguntas em aberto`. Marque `[x]` quando responder.")),
    ];
    c.push(if pequena {
        aviso("Cabe numa task pequena", total <= CRITERIOS_DE_UMA_PEQUENA, format!("{total} critérios: talvez ela precise de um plano. Desmarque \"Task pequena\" para ter a etapa Planejar."))
    } else {
        let fora = spec.texto_da_secao(spec::FORA_DO_ESCOPO);
        let declarado = !fora.trim_matches(|ch: char| ch == '-' || ch.is_whitespace()).is_empty();
        aviso("Fora do escopo declarado", declarado, "Diga o que esta task NÃO faz: evita que a IA amplie o escopo.")
    });
    c
}

/// `true` se `palavra` aparece como palavra inteira em `texto` (ambos normalizados).
pub(super) fn contem_palavra(texto: &str, palavra: &str) -> bool {
    let borda = |c: Option<char>| !c.is_some_and(char::is_alphanumeric);
    texto.match_indices(palavra).any(|(i, _)| borda(texto[..i].chars().next_back()) && borda(texto[i + palavra.len()..].chars().next()))
}
