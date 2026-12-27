//! O relatório de regras de negócio em HTML: um arquivo só, sem dependências,
//! com o fluxograma de cada fluxo, as regras de cada etapa, o que está bom e o
//! que precisa de atenção (no estilo de `fluxograma-e-analise.html`).
//!
//! Quem escreve o conteúdo é o Analista de negócio (JSON por schema, em
//! `analises.rs`); quem monta o HTML é este arquivo. Assim o desenho é sempre o
//! mesmo, e a IA não gasta tokens escrevendo HTML.
//!
//! Todo texto passa por `esc` (o conteúdo vem do código e da IA: nada vira HTML
//! sem querer); `código` entre crases vira `<code>`.

use serde::{Deserialize, Serialize};

// --- O conteúdo (espelho do schemas/regras-de-negocio.json) -------------------

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct RelatorioDeNegocio {
    pub titulo: String,
    pub resumo: String,
    pub numeros: Vec<Numero>,
    pub camadas: Vec<Camada>,
    pub o_que_e: Vec<String>,
    pub fluxos: Vec<Fluxo>,
    pub positivos: Vec<Positivo>,
    pub atencao: Vec<Atencao>,
    pub prioridades: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Numero {
    pub valor: String,
    pub rotulo: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Camada {
    pub nome: String,
    pub componentes: Vec<Componente>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Componente {
    pub nome: String,
    pub papel: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Fluxo {
    pub id: String,
    /// Nome curto (vai no menu): "CreateGraph".
    pub nome: String,
    /// Uma frase que diz o que importa: "O gênesis vai para o disco antes do cache".
    pub titulo: String,
    pub passos: Vec<Passo>,
    pub regras: Vec<Regra>,
    pub observar: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Passo {
    /// inicio | passo | decisao | risco | fim
    pub tipo: String,
    pub texto: String,
    /// Na decisão: o que acontece no "não".
    pub senao: String,
    /// `arquivo:linha`.
    pub onde: String,
    /// No risco: o `id` do item em `atencao`.
    pub risco: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Regra {
    pub regra: String,
    pub onde: String,
    pub garantida_por: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Positivo {
    pub titulo: String,
    pub texto: String,
    pub onde: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Atencao {
    pub id: String,
    pub titulo: String,
    /// alta | media | baixa
    pub gravidade: String,
    pub categoria: String,
    pub texto: String,
    pub onde: String,
}

impl RelatorioDeNegocio {
    /// Todas as regras, para o prompt dos agentes (curto: uma por linha).
    pub fn regras_para_prompt(&self, maximo: usize) -> String {
        let mut linhas = Vec::new();
        for f in &self.fluxos {
            for r in &f.regras {
                linhas.push(format!("- [{}] {} ({})", f.nome, r.regra, r.onde));
            }
        }
        linhas.truncate(maximo);
        linhas.join("\n")
    }

    pub fn total_de_regras(&self) -> usize {
        self.fluxos.iter().map(|f| f.regras.len()).sum()
    }
}

// --- O HTML ------------------------------------------------------------------

/// Escapa o texto para HTML.
pub fn esc(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Escapa e transforma `código` em `<code>código</code>`.
fn rico(t: &str) -> String {
    esc(t).split('`').enumerate().map(|(i, parte)| if i % 2 == 1 { format!("<code>{parte}</code>") } else { parte.to_string() }).collect()
}

/// Um id seguro para âncora HTML.
fn ancora(id: &str) -> String {
    let s: String = id.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    if s.trim_matches('-').is_empty() { "secao".into() } else { s }
}

/// Claro e escuro pelo sistema. Vai dentro do relatório: ele é um arquivo só.
const CSS: &str = include_str!("../modelos/relatorio.css");

fn cada<T>(itens: &[T], f: impl Fn(&T) -> String) -> String {
    itens.iter().map(f).collect()
}

/// Os itens entre `abre` e `fecha`; sem nenhum, nada.
fn lista<T>(abre: &str, itens: &[T], f: impl Fn(&T) -> String, fecha: &str) -> String {
    if itens.is_empty() { String::new() } else { format!("{abre}{}{fecha}", cada(itens, f)) }
}

/// O HTML completo. `projeto` vai na etiqueta do topo; `rodape` diz quando e com quê.
pub fn html(r: &RelatorioDeNegocio, projeto: &str, rodape: &str) -> String {
    let projeto = esc(projeto);
    [
        format!("<!doctype html>\n<html lang=\"pt-BR\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{projeto} · regras de negócio</title>\n<style>{CSS}</style>\n</head>\n<body>\n"),
        cabecalho(r, &projeto),
        menu(r),
        lista("<section id=\"o-que-e\"><div class=\"wrap\"><h2>O que o sistema faz</h2><div class=\"cols\">", &r.o_que_e, |p| format!("<p class=\"lead\">{}</p>", rico(p)), "</div></div></section>\n"),
        cada(&r.fluxos, |f| fluxograma(f, &r.atencao)),
        tabela_de_regras(&r.fluxos),
        analise(r),
        format!("</main>\n<footer class=\"wrap\">{}</footer>\n</body>\n</html>\n", esc(rodape)),
    ]
    .concat()
}

/// Etiqueta, veredito, resumo, números e as camadas da arquitetura.
fn cabecalho(r: &RelatorioDeNegocio, projeto: &str) -> String {
    let numeros = lista("<div class=\"figs\">", &r.numeros, |n| format!("<div><b>{}</b><span>{}</span></div>", esc(&n.valor), rico(&n.rotulo)), "</div>\n");
    let componente = |c: &Componente| format!("<div class=\"comp\"><b>{}</b><span>{}</span></div>", rico(&c.nome), rico(&c.papel));
    let camadas = lista(
        "<figure class=\"camadas\" aria-label=\"Camadas da arquitetura\">\n",
        &r.camadas,
        |c| format!("<div class=\"camada\"><div class=\"rot\">{}</div><div class=\"comps\">{}</div></div>\n", esc(&c.nome), cada(&c.componentes, componente)),
        "<figcaption>As camadas, de fora para dentro.</figcaption></figure>\n",
    );
    format!(
        "<header class=\"wrap\">\n<div class=\"tab\">{projeto}</div>\n<h1>{}</h1>\n<div class=\"top\">\n<p class=\"dek\">{}</p>\n{numeros}</div>\n{camadas}</header>\n",
        rico(&r.titulo),
        rico(&r.resumo)
    )
}

fn menu(r: &RelatorioDeNegocio) -> String {
    let o_que_e = if r.o_que_e.is_empty() { "" } else { "<a href=\"#o-que-e\">O que é</a>" };
    let fluxos = cada(&r.fluxos, |f| format!("<a href=\"#{}\">{}</a>", ancora(&f.id), esc(&f.nome)));
    format!("<nav aria-label=\"Seções\"><div class=\"wrap scroll\">{o_que_e}{fluxos}<a href=\"#regras\">Regras</a><a href=\"#positivos\">Pontos positivos</a><a href=\"#atencao\">Atenção</a><a href=\"#prioridades\">Prioridades</a></div></nav>\n<main>\n")
}

/// Um fluxo: os passos em ordem e, ao lado, as regras dele e o que observar.
fn fluxograma(f: &Fluxo, atencao: &[Atencao]) -> String {
    let regra = |r: &Regra| format!("<li>{}<span class=\"w\">{} · {}</span></li>", rico(&r.regra), esc(&r.onde), rico(&r.garantida_por));
    format!(
        "<section id=\"{}\"><div class=\"wrap\"><h2>{}: {}</h2>\n<div class=\"legend\"><span><i class=\"lt\"></i>início e fim</span><span><i class=\"lq\"></i>decisão (segue = sim)</span><span><i class=\"lr\"></i>risco, com link para a análise</span></div>\n<div class=\"fg\"><ol class=\"flow\">{}</ol>\n<div class=\"notes\">{}{}</div></div></div></section>\n",
        ancora(&f.id),
        esc(&f.nome),
        rico(&f.titulo),
        cada(&f.passos, |p| passo(p, atencao)),
        lista("<h3>Regras de negócio</h3><ul class=\"regras\">", &f.regras, regra, "</ul>"),
        lista("<h3>O que observar</h3><ul>", &f.observar, |o| format!("<li>{}</li>", rico(o)), "</ul>"),
    )
}

fn passo(p: &Passo, atencao: &[Atencao]) -> String {
    let classe = match p.tipo.as_str() {
        "inicio" | "fim" => "t",
        "decisao" => "q",
        "risco" => "r",
        _ => "",
    };
    let senao = if classe == "q" && !p.senao.is_empty() { format!("<span class=\"no\">não → {}</span>", rico(&p.senao)) } else { String::new() };
    let onde = if p.onde.is_empty() { String::new() } else { format!("<span class=\"w\">{}</span>", esc(&p.onde)) };
    let bandeira = if classe == "r" && !p.risco.is_empty() {
        let titulo = atencao.iter().find(|a| a.id == p.risco).map_or(&p.risco, |a| &a.titulo);
        format!("<a class=\"flag\" href=\"#{}\">risco: {}</a>", ancora(&p.risco), esc(titulo))
    } else {
        String::new()
    };
    format!("<li class=\"{classe}\"><div>{}{senao}{onde}{bandeira}</div></li>", rico(&p.texto))
}

fn tabela_de_regras(fluxos: &[Fluxo]) -> String {
    let linhas = cada(fluxos, |f| cada(&f.regras, |r| format!("<tr><td>{}</td><td>{}</td><td><code>{}</code></td><td>{}</td></tr>", esc(&f.nome), rico(&r.regra), esc(&r.onde), rico(&r.garantida_por))));
    format!("<section id=\"regras\"><div class=\"wrap\"><h2>Todas as regras de negócio</h2><div class=\"scroll\"><table><thead><tr><th>Fluxo</th><th>Regra</th><th>Onde</th><th>Garantida por</th></tr></thead><tbody>{linhas}</tbody></table></div></div></section>\n")
}

/// O que está bom, o que precisa de atenção e por onde começar.
fn analise(r: &RelatorioDeNegocio) -> String {
    let positivos = cada(&r.positivos, |p| format!("<article><h3>{}</h3><p>{}</p><p class=\"ref\">{}</p></article>", rico(&p.titulo), rico(&p.texto), esc(&p.onde)));
    let atencao = cada(&r.atencao, |a| {
        let sev = match a.gravidade.as_str() {
            "alta" => "a",
            "media" => "m",
            _ => "b",
        };
        format!(
            "<article id=\"{}\"><div class=\"sev {sev}\">gravidade {}<br><span class=\"ref\">{}</span></div><div><h3>{}</h3><p>{}</p><p class=\"ref\">{}</p></div></article>",
            ancora(&a.id),
            esc(&a.gravidade),
            esc(&a.categoria),
            rico(&a.titulo),
            rico(&a.texto),
            esc(&a.onde)
        )
    });
    let prioridades = cada(&r.prioridades, |p| format!("<li>{}</li>", rico(p)));
    format!(
        "<section id=\"positivos\"><div class=\"wrap\"><h2>O que está bom</h2><div class=\"pts\">{positivos}</div></div></section>\n\
         <section id=\"atencao\" class=\"neg\"><div class=\"wrap\"><h2>O que precisa de atenção</h2>{atencao}</div></section>\n\
         <section id=\"prioridades\"><div class=\"wrap\"><h2>Por onde começar</h2><ol class=\"steps\">{prioridades}</ol></div></section>\n"
    )
}

#[cfg(test)]
mod testes {
    use super::*;

    fn exemplo() -> RelatorioDeNegocio {
        RelatorioDeNegocio {
            titulo: "Serviço de <pedidos>".into(),
            resumo: "Usa `cache`.".into(),
            fluxos: vec![Fluxo {
                id: "Criar Pedido".into(),
                nome: "Criar pedido".into(),
                titulo: "valida antes de gravar".into(),
                passos: vec![
                    Passo { tipo: "inicio".into(), texto: "POST /pedidos".into(), ..Default::default() },
                    Passo { tipo: "decisao".into(), texto: "Tem itens?".into(), senao: "400".into(), onde: "pedido.rs:10".into(), ..Default::default() },
                    Passo { tipo: "risco".into(), texto: "grava".into(), risco: "corrida".into(), ..Default::default() },
                ],
                regras: vec![Regra { regra: "Pedido precisa de 1 item".into(), onde: "pedido.rs:12".into(), garantida_por: "validação".into() }],
                observar: vec![],
            }],
            atencao: vec![Atencao { id: "corrida".into(), titulo: "Corrida no estoque".into(), gravidade: "alta".into(), ..Default::default() }],
            ..Default::default()
        }
    }

    #[test]
    fn escapa_o_texto_e_marca_codigo() {
        let html = html(&exemplo(), "loja", "gerado");
        assert!(html.contains("Serviço de &lt;pedidos&gt;"), "nada do conteúdo vira HTML");
        assert!(html.contains("Usa <code>cache</code>."));
    }

    #[test]
    fn fluxo_vira_lista_com_decisao_e_risco_ligado() {
        let html = html(&exemplo(), "loja", "gerado");
        assert!(html.contains("<section id=\"criar-pedido\">"));
        assert!(html.contains("<li class=\"q\"><div>Tem itens?<span class=\"no\">não → 400</span>"));
        assert!(html.contains("<a class=\"flag\" href=\"#corrida\">risco: Corrida no estoque</a>"));
        assert!(html.contains("<article id=\"corrida\">"), "o link do risco tem destino");
    }

    #[test]
    fn regras_para_o_prompt_sao_curtas() {
        assert_eq!(exemplo().regras_para_prompt(10), "- [Criar pedido] Pedido precisa de 1 item (pedido.rs:12)");
        assert_eq!(exemplo().total_de_regras(), 1);
    }
}
