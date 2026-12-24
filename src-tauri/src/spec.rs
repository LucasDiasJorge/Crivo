//! Leitura do `spec.md` de uma task. Funções puras: recebem texto, devolvem dados.
//!
//! O formato da spec (o mesmo do modelo em `modelos/spec.md`):
//!
//! ```markdown
//! # Título
//! ## Objetivo
//! ## Contexto
//! ## Critérios de aceite
//! - CA-01: Dado ..., quando ..., então ...
//! ## Fora do escopo
//! ## Perguntas em aberto
//! - [ ] pergunta ainda sem resposta
//! - [x] pergunta respondida → resposta
//! ## Plano
//! ```
//!
//! Comentários HTML (`<!-- ... -->`) são dicas do modelo e são ignorados.
//! Os nomes das seções são comparados sem acento e sem maiúsculas.

use serde::Serialize;

/// A spec já lida.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Spec {
    pub titulo: String,
    pub secoes: Vec<Secao>,
    pub criterios: Vec<Criterio>,
    pub perguntas_abertas: Vec<String>,
}

/// Uma seção `## Nome` e o texto até a próxima.
#[derive(Debug, Clone, Serialize)]
pub struct Secao {
    pub nome: String,
    /// Nome normalizado (sem acento, minúsculo), usado para procurar.
    pub chave: String,
    pub conteudo: String,
}

/// Um critério de aceite: `CA-01` e o texto.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Criterio {
    pub id: String,
    pub texto: String,
}

// Chaves (normalizadas) das seções que o app conhece.
pub const OBJETIVO: &str = "objetivo";
pub const CRITERIOS: &str = "criterios de aceite";
pub const FORA_DO_ESCOPO: &str = "fora do escopo";
pub const PERGUNTAS: &str = "perguntas em aberto";
pub const PLANO: &str = "plano";

impl Spec {
    /// Procura uma seção pela chave normalizada (ex.: `spec::PLANO`).
    ///
    /// O `&'a` diz ao compilador: a `&Secao` devolvida vive tanto quanto o `&self`.
    /// (O Rust deduziria sozinho; está escrito para você ver como é.)
    pub fn secao<'a>(&'a self, chave: &str) -> Option<&'a Secao> {
        self.secoes.iter().find(|s| s.chave == chave)
    }

    /// Conteúdo da seção sem espaços nas pontas, ou `""` se ela não existe.
    pub fn texto_da_secao(&self, chave: &str) -> &str {
        self.secao(chave).map(|s| s.conteudo.trim()).unwrap_or("")
    }
}

/// Lê o Markdown da spec.
pub fn analisar(markdown: &str) -> Spec {
    let limpo = remover_comentarios(markdown);
    let mut spec = Spec::default();
    // A seção sendo montada: (nome, linhas). `Option` porque antes do primeiro `##` não há seção.
    let mut atual: Option<(String, Vec<&str>)> = None;

    for linha in limpo.lines() {
        if let Some(titulo) = linha.strip_prefix("# ") {
            if spec.titulo.is_empty() {
                spec.titulo = titulo.trim().to_string();
            }
            continue;
        }
        if let Some(nome) = linha.strip_prefix("## ") {
            // Fecha a seção anterior (se houver) e abre a nova.
            if let Some((n, linhas)) = atual.take() {
                spec.secoes.push(nova_secao(n, &linhas));
            }
            atual = Some((nome.trim().to_string(), Vec::new()));
            continue;
        }
        if let Some((_, linhas)) = atual.as_mut() {
            linhas.push(linha);
        }
    }
    if let Some((n, linhas)) = atual {
        spec.secoes.push(nova_secao(n, &linhas));
    }

    let criterios_md = spec.texto_da_secao(CRITERIOS).to_string();
    spec.criterios = criterios_md.lines().filter_map(ler_criterio).collect();

    let perguntas_md = spec.texto_da_secao(PERGUNTAS).to_string();
    spec.perguntas_abertas = perguntas_md.lines().filter_map(pergunta_aberta).collect();

    spec
}

fn nova_secao(nome: String, linhas: &[&str]) -> Secao {
    Secao { chave: normalizar(&nome), nome, conteudo: linhas.join("\n") }
}

/// Tira os comentários `<!-- ... -->` (podem ocupar várias linhas).
pub fn remover_comentarios(md: &str) -> String {
    let mut saida = String::with_capacity(md.len());
    let mut resto = md;
    while let Some(inicio) = resto.find("<!--") {
        saida.push_str(&resto[..inicio]);
        match resto[inicio..].find("-->") {
            Some(fim) => resto = &resto[inicio + fim + 3..],
            None => {
                resto = ""; // comentário sem fim: descarta o resto
            }
        }
    }
    saida.push_str(resto);
    saida
}

/// Minúsculas e sem acento: "Critérios de Aceite" → "criterios de aceite".
pub fn normalizar(texto: &str) -> String {
    texto
        .trim()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'u',
            'ç' | 'Ç' => 'c',
            outro => outro.to_ascii_lowercase(),
        })
        .collect()
}

/// Tira o marcador de lista do começo da linha: `- `, `* `, `1. `, `[ ] `, `**`.
fn sem_marcador(linha: &str) -> &str {
    let mut s = linha.trim();
    for prefixo in ["- ", "* ", "+ "] {
        if let Some(r) = s.strip_prefix(prefixo) {
            s = r.trim_start();
            break;
        }
    }
    // Lista numerada: "1. texto"
    if let Some(pos) = s.find(". ") {
        if pos > 0 && s[..pos].chars().all(|c| c.is_ascii_digit()) {
            s = s[pos + 2..].trim_start();
        }
    }
    for caixa in ["[ ] ", "[x] ", "[X] "] {
        if let Some(r) = s.strip_prefix(caixa) {
            s = r.trim_start();
        }
    }
    s
}

/// Reconhece uma linha de critério: `- CA-01: texto`, `- **CA-01** — texto`,
/// `- [ ] CA-1. texto`. Devolve `None` para linhas que não são critério.
fn ler_criterio(linha: &str) -> Option<Criterio> {
    let s = sem_marcador(linha).trim_start_matches('*');
    let resto = s.strip_prefix("CA-").or_else(|| s.strip_prefix("ca-"))?;
    let digitos: String = resto.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digitos.is_empty() {
        return None;
    }
    let numero: u32 = digitos.parse().ok()?;
    // Depois do número: tira `**`, `:`, `—`, `-`, `.` e espaços.
    let texto = resto[digitos.len()..]
        .trim_start_matches(|c: char| c == '*' || c == ':' || c == '—' || c == '-' || c == '.' || c.is_whitespace())
        .trim()
        .to_string();
    Some(Criterio { id: format!("CA-{numero:02}"), texto })
}

/// Uma pergunta conta como aberta se não estiver marcada `[x]` e não for "nenhuma".
fn pergunta_aberta(linha: &str) -> Option<String> {
    let t = linha.trim();
    if !(t.starts_with('-') || t.starts_with('*')) {
        return None;
    }
    let marcada = t.contains("[x]") || t.contains("[X]");
    let texto = sem_marcador(t).to_string();
    if marcada || texto.is_empty() || normalizar(&texto).starts_with("nenhuma") {
        return None;
    }
    Some(texto)
}

/// Põe as linhas no fim da seção `## nome` (criando a seção no fim, se faltar).
pub fn acrescentar_na_secao(markdown: &str, nome: &str, novas: &[String]) -> String {
    let (novas, chave) = (novas.join("\n"), normalizar(nome));
    let linhas: Vec<&str> = markdown.lines().collect();
    let Some(i) = linhas.iter().position(|l| l.strip_prefix("## ").is_some_and(|n| normalizar(n) == chave)) else {
        return format!("{}\n\n## {nome}\n\n{novas}\n", markdown.trim_end());
    };
    let fim = linhas[i + 1..].iter().position(|l| l.starts_with("## ")).map(|p| i + 1 + p).unwrap_or(linhas.len());
    let secao = format!("{}\n{novas}", linhas[i..fim].join("\n").trim_end());
    let mut partes = vec![linhas[..i].join("\n"), secao];
    if fim < linhas.len() {
        partes.push(String::new());
        partes.push(linhas[fim..].join("\n"));
    }
    format!("{}\n", partes.join("\n").trim_end())
}

/// Troca o conteúdo de uma seção `## <nome>` (criando-a no fim, se faltar).
/// Usado para aplicar o plano proposto dentro de `## Plano`.
pub fn substituir_secao(markdown: &str, nome: &str, conteudo: &str) -> String {
    let chave = normalizar(nome);
    let linhas: Vec<&str> = markdown.lines().collect();
    let inicio = linhas
        .iter()
        .position(|l| l.strip_prefix("## ").map(|n| normalizar(n) == chave).unwrap_or(false));

    let bloco = format!("## {nome}\n\n{}\n", conteudo.trim());
    match inicio {
        None => format!("{}\n\n{bloco}", markdown.trim_end()),
        Some(i) => {
            // Fim = a próxima linha que abre seção (## ), ou o fim do arquivo.
            let fim = linhas[i + 1..]
                .iter()
                .position(|l| l.starts_with("## "))
                .map(|p| i + 1 + p)
                .unwrap_or(linhas.len());
            let antes = linhas[..i].join("\n");
            let depois = linhas[fim..].join("\n");
            let mut saida = format!("{}\n\n{bloco}", antes.trim_end());
            if !depois.is_empty() {
                saida.push('\n');
                saida.push_str(&depois);
                saida.push('\n');
            }
            saida.trim_start().to_string()
        }
    }
}

/// Anota na seção `## Perguntas em aberto` que uma pergunta foi respondida:
/// `- [x] pergunta → resposta`. Se a pergunta já está na seção (aberta ou com
/// outra resposta), a linha dela é trocada; senão, entra no fim.
pub fn anotar_resposta(markdown: &str, pergunta: &str, resposta: &str) -> String {
    let em_uma_linha = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let nova = format!("- [x] {} → {}", em_uma_linha(pergunta), em_uma_linha(resposta));
    let chave = normalizar(&em_uma_linha(pergunta));
    let spec = analisar(markdown);
    let mut linhas: Vec<String> = spec.texto_da_secao(PERGUNTAS).lines().map(str::to_string).collect();
    // O texto da pergunta numa linha: sem o marcador e sem a resposta.
    let da_linha = |l: &str| normalizar(sem_marcador(l).split(" → ").next().unwrap_or(""));
    match linhas.iter().position(|l| da_linha(l) == chave) {
        Some(i) => linhas[i] = nova,
        None => linhas.push(nova),
    }
    substituir_secao(markdown, "Perguntas em aberto", linhas.join("\n").trim())
}

#[cfg(test)]
mod testes {
    use super::*;

    const EXEMPLO: &str = "# Login com Google\n\n## Objetivo\nEntrar com a conta Google.\n<!-- dica -->\n\n## Critérios de Aceite\n- CA-01: Dado um usuário novo, quando entra, então a conta é criada\n- **CA-2** — Dado erro do Google, então mostra a mensagem\n- texto solto\n\n## Perguntas em aberto\n- [ ] Qual escopo do OAuth?\n- [x] Precisa de 2FA? → não\n\n## Plano\n";

    #[test]
    fn le_titulo_secoes_e_criterios() {
        let s = analisar(EXEMPLO);
        assert_eq!(s.titulo, "Login com Google");
        assert_eq!(s.texto_da_secao(OBJETIVO), "Entrar com a conta Google.");
        assert_eq!(s.criterios.len(), 2);
        assert_eq!(s.criterios[1].id, "CA-02");
        assert_eq!(s.criterios[1].texto, "Dado erro do Google, então mostra a mensagem");
    }

    #[test]
    fn so_perguntas_sem_x_contam_como_abertas() {
        let s = analisar(EXEMPLO);
        assert_eq!(s.perguntas_abertas, vec!["Qual escopo do OAuth?".to_string()]);
    }

    #[test]
    fn comentario_nao_vira_criterio() {
        let s = analisar("## Critérios de aceite\n<!-- - CA-01: exemplo -->\n- CA-01: real\n");
        assert_eq!(s.criterios.len(), 1);
        assert_eq!(s.criterios[0].texto, "real");
    }

    #[test]
    fn substitui_secao_existente_sem_mexer_no_resto() {
        let md = "# T\n\n## Plano\nvelho\n\n## Outra\nfica\n";
        let novo = substituir_secao(md, "Plano", "novo plano");
        assert!(novo.contains("## Plano\n\nnovo plano"));
        assert!(!novo.contains("velho"));
        assert!(novo.contains("## Outra\nfica"));
    }

    #[test]
    fn cria_secao_que_falta_no_fim() {
        let novo = substituir_secao("# T\n\n## Objetivo\nx\n", "Plano", "p");
        assert!(novo.ends_with("## Plano\n\np\n"));
    }

    #[test]
    fn resposta_vira_linha_marcada_na_spec() {
        // Pergunta que já estava na spec: a linha dela é trocada, no lugar.
        let md = anotar_resposta(EXEMPLO, "Qual escopo do OAuth?", "email\ne perfil");
        let s = analisar(&md);
        assert!(s.perguntas_abertas.is_empty());
        assert!(md.contains("- [x] Qual escopo do OAuth? → email e perfil\n- [x] Precisa de 2FA? → não"));
        assert_eq!(s.criterios.len(), 2, "o resto fica como estava");
        // Pergunta nova: entra no fim. Responder de novo troca a resposta.
        let md = anotar_resposta(&md, "E sem internet?", "avisa");
        let md = anotar_resposta(&md, "E sem internet?", "tenta de novo");
        assert_eq!(md.matches("E sem internet?").count(), 1);
        assert!(md.contains("- [x] E sem internet? → tenta de novo"));
        // Sem a seção, ela é criada.
        assert!(anotar_resposta("# T\n", "A?", "b").contains("## Perguntas em aberto\n\n- [x] A? → b"));
    }

    #[test]
    fn normaliza_acentos() {
        assert_eq!(normalizar("Critérios de Aceite"), "criterios de aceite");
    }
}
