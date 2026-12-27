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

use serde::{Deserialize, Serialize};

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
    /// Como você quer que ele seja provado (`- CA-01 [http]: …`).
    pub prova: Prova,
}

/// O tipo de prova de um critério. Quem escolhe é você, na spec.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Prova {
    /// O QA escolhe.
    #[default]
    Livre,
    Comando,
    Http,
    Tela,
    Playwright,
}

impl Prova {
    const TODAS: [(Prova, &'static str); 4] = [(Prova::Comando, "comando"), (Prova::Http, "http"), (Prova::Tela, "tela"), (Prova::Playwright, "playwright")];

    /// Como se escreve na spec (`""` = o QA escolhe).
    pub fn marca(self) -> &'static str {
        Self::TODAS.iter().find(|(p, _)| *p == self).map_or("", |(_, m)| m)
    }

    /// O que o QA tem que fazer.
    pub fn pedido(self) -> &'static str {
        match self {
            Prova::Livre => "",
            Prova::Comando => "rode um comando (ou os testes do projeto) e confira a saída",
            Prova::Http => "faça a requisição HTTP e confira o status e o corpo da resposta",
            Prova::Tela => "confira na tela, no navegador, como quem usa; guarde um print",
            Prova::Playwright => "escreva um teste do Playwright (tipo de script `playwright`), que o app roda",
        }
    }
}

/// Um critério nos três campos do formato "Dado…, quando…, então…".
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CriterioEmCampos {
    pub dado: String,
    pub quando: String,
    pub entao: String,
    pub prova: Prova,
}

impl CriterioEmCampos {
    /// A linha da spec: `- CA-01 [http]: Dado x, quando y, então z.`
    pub fn linha(&self, id: &str) -> String {
        // Uma linha só, sem a palavra que o campo já diz nem a pontuação que une os três.
        let limpar = |texto: &str, palavra: &str| {
            let t = texto.split_whitespace().collect::<Vec<_>>().join(" ");
            let sem = t.split_once(' ').filter(|(p, _)| normalizar(p) == palavra).map(|(_, r)| r.to_string()).unwrap_or(t);
            sem.trim_end_matches(['.', ',', ';', ' ']).to_string()
        };
        let marca = if self.prova == Prova::Livre { String::new() } else { format!(" [{}]", self.prova.marca()) };
        format!("- {id}{marca}: Dado {}, quando {}, então {}.", limpar(&self.dado, "dado"), limpar(&self.quando, "quando"), limpar(&self.entao, "entao"))
    }
}

/// Põe um critério na spec: troca a linha do `id` ou, sem ele, entra no fim com o
/// próximo número. Devolve a spec e o id.
pub fn gravar_criterio(markdown: &str, id: &str, campos: &CriterioEmCampos) -> (String, String) {
    let spec = analisar(markdown);
    // O `CA-01:` vazio do modelo é o lugar do primeiro.
    let vazio = spec.criterios.iter().find(|c| c.texto.is_empty()).map(|c| c.id.clone());
    let alvo = if id.is_empty() { vazio } else { spec.criterios.iter().find(|c| c.id == id).map(|c| c.id.clone()) };
    let id = alvo.clone().unwrap_or_else(|| spec.proximo_criterio());
    let linha = campos.linha(&id);
    if alvo.is_none() {
        return (acrescentar_na_secao(markdown, "Critérios de aceite", &[linha]), id);
    }
    // Só dentro da seção: o plano também pode ter linhas que começam com `CA-01`.
    let (mut dentro, mut trocou) = (false, false);
    let linhas: Vec<String> = markdown
        .lines()
        .map(|l| {
            if let Some(nome) = l.strip_prefix("## ") {
                dentro = normalizar(nome) == CRITERIOS;
            }
            if dentro && !trocou && ler_criterio(l).is_some_and(|c| c.id == id) {
                trocou = true;
                return linha.clone();
            }
            l.to_string()
        })
        .collect();
    (format!("{}\n", linhas.join("\n").trim_end()), id)
}

/// A spec como vai para os agentes: sem os comentários do modelo, que são dicas para
/// quem escreve, e sem as seções que ficaram vazias.
pub fn para_o_prompt(markdown: &str) -> String {
    let limpo = remover_comentarios(markdown);
    let linhas: Vec<&str> = limpo.lines().map(str::trim_end).collect();
    let vazia = |l: &str| l.is_empty() || matches!(l.trim(), "-" | "*") || ler_criterio(l).is_some_and(|c| c.texto.is_empty());
    let mut saida: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < linhas.len() {
        if linhas[i].starts_with("## ") {
            let fim = linhas[i + 1..].iter().position(|l| l.starts_with("## ")).map_or(linhas.len(), |p| i + 1 + p);
            if linhas[i + 1..fim].iter().all(|l| vazia(l)) {
                i = fim;
                continue;
            }
        }
        // Uma linha em branco basta (onde havia um comentário sobravam várias).
        if !(linhas[i].is_empty() && saida.last().map_or(true, |l| l.is_empty())) {
            saida.push(linhas[i]);
        }
        i += 1;
    }
    saida.join("\n").trim_end().to_string()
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

    /// O id para um critério novo: o maior número em uso + 1.
    pub fn proximo_criterio(&self) -> String {
        let maior = self.criterios.iter().filter_map(|c| c.id.strip_prefix("CA-")?.parse::<u32>().ok()).max();
        format!("CA-{:02}", maior.unwrap_or(0) + 1)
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
    let sem_pontuacao = |t: &str| t.trim_start_matches(|c: char| c == '*' || c == ':' || c == '—' || c == '-' || c == '.' || c.is_whitespace()).trim().to_string();
    let mut texto = sem_pontuacao(&resto[digitos.len()..]);
    // `[http]`: o tipo de prova. Outra coisa entre colchetes é texto do critério.
    let mut prova = Prova::Livre;
    if let Some((marca, depois)) = texto.strip_prefix('[').and_then(|t| t.split_once(']')) {
        if let Some((p, _)) = Prova::TODAS.iter().find(|(_, m)| normalizar(marca) == *m) {
            prova = *p;
            texto = sem_pontuacao(depois);
        }
    }
    Some(Criterio { id: format!("CA-{numero:02}"), texto, prova })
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
    fn le_e_grava_o_tipo_de_prova() {
        let md = "# T\n\n## Critérios de aceite\n- CA-01 [http]: Dado a, então b\n- CA-02: [beta] então c\n- **CA-03** [Playwright] — então d\n\n## Plano\n- CA-01: curl\n";
        let s = analisar(md);
        assert_eq!(s.criterios.iter().map(|c| (c.prova, c.texto.as_str())).collect::<Vec<_>>(), [(Prova::Http, "Dado a, então b"), (Prova::Livre, "[beta] então c"), (Prova::Playwright, "então d")]);

        let campos = CriterioEmCampos { dado: "Dado um  cliente,".into(), quando: "salva".into(), entao: "então aparece\nna lista.".into(), prova: Prova::Tela };
        let (novo, id) = gravar_criterio(md, "", &campos);
        assert_eq!(id, "CA-04");
        assert!(novo.contains("- CA-04 [tela]: Dado um cliente, quando salva, então aparece na lista."), "{novo}");
        let (trocado, _) = gravar_criterio(&novo, "CA-01", &campos);
        assert!(trocado.contains("- CA-01 [tela]: Dado um cliente") && trocado.contains("- CA-01: curl") && !trocado.contains("Dado a,"), "{trocado}");
        // Na spec em branco, o primeiro ocupa o lugar do vazio.
        let (primeiro, id) = gravar_criterio("## Critérios de aceite\n- CA-01: \n", "", &campos);
        assert_eq!((id.as_str(), analisar(&primeiro).criterios.len()), ("CA-01", 1));
    }

    #[test]
    fn para_o_prompt_vai_sem_dicas_nem_secoes_vazias() {
        let modelo = include_str!("../modelos/spec.md").replace("{{titulo}}", "T");
        let limpo = para_o_prompt(&modelo);
        assert!(!limpo.contains("<!--") && !limpo.contains("\n\n\n") && limpo.len() < modelo.len() / 2, "{limpo}");
        let cheia = "# T\n\n## Objetivo\n<!-- dica\nlonga -->\nSomar.\n\n## Contexto\n<!-- dica -->\n\n## Fora do escopo\n- \n\n## Plano\n- CA-01: x";
        assert_eq!(para_o_prompt(cheia), "# T\n\n## Objetivo\n\nSomar.\n\n## Plano\n- CA-01: x");
    }

    #[test]
    fn le_titulo_secoes_e_criterios() {
        let s = analisar(EXEMPLO);
        assert_eq!(s.titulo, "Login com Google");
        assert_eq!(s.texto_da_secao(OBJETIVO), "Entrar com a conta Google.");
        assert_eq!(s.criterios.len(), 2);
        assert_eq!(s.criterios[1].id, "CA-02");
        assert_eq!(s.criterios[1].texto, "Dado erro do Google, então mostra a mensagem");
        assert_eq!((s.proximo_criterio(), analisar("").proximo_criterio()), ("CA-03".to_string(), "CA-01".to_string()));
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
