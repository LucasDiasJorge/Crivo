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

// ---------------------------------------------------------------------------
// O conteúdo (espelho do schemas/regras-de-negocio.json)
// ---------------------------------------------------------------------------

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
    /// Todas as regras, para o prompt dos funcionários (curto: uma por linha).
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

// ---------------------------------------------------------------------------
// HTML
// ---------------------------------------------------------------------------

/// Escapa o texto para HTML.
pub fn esc(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Escapa e transforma `código` em `<code>código</code>`.
fn rico(t: &str) -> String {
    let e = esc(t);
    let mut saida = String::new();
    for (i, parte) in e.split('`').enumerate() {
        if i % 2 == 1 {
            saida.push_str(&format!("<code>{parte}</code>"));
        } else {
            saida.push_str(parte);
        }
    }
    saida
}

/// Um id seguro para âncora HTML.
fn ancora(id: &str) -> String {
    let s: String = id.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    if s.trim_matches('-').is_empty() { "secao".into() } else { s }
}

/// O HTML completo. `projeto` vai na etiqueta do topo; `rodape` diz quando e com quê.
pub fn html(r: &RelatorioDeNegocio, projeto: &str, rodape: &str) -> String {
    let mut h = String::with_capacity(32_000);
    h.push_str(&format!(
        "<!doctype html>\n<html lang=\"pt-BR\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{} · regras de negócio</title>\n<style>{CSS}</style>\n</head>\n<body>\n",
        esc(projeto)
    ));

    // Cabeçalho: etiqueta, veredito, resumo e números.
    h.push_str(&format!("<header class=\"wrap\">\n<div class=\"tab\">{}</div>\n<h1>{}</h1>\n<div class=\"top\">\n<p class=\"dek\">{}</p>\n", esc(projeto), rico(&r.titulo), rico(&r.resumo)));
    if !r.numeros.is_empty() {
        h.push_str("<div class=\"figs\">");
        for n in &r.numeros {
            h.push_str(&format!("<div><b>{}</b><span>{}</span></div>", esc(&n.valor), rico(&n.rotulo)));
        }
        h.push_str("</div>\n");
    }
    h.push_str("</div>\n");
    if !r.camadas.is_empty() {
        h.push_str("<figure class=\"camadas\" aria-label=\"Camadas da arquitetura\">\n");
        for c in &r.camadas {
            h.push_str(&format!("<div class=\"camada\"><div class=\"rot\">{}</div><div class=\"comps\">", esc(&c.nome)));
            for comp in &c.componentes {
                h.push_str(&format!("<div class=\"comp\"><b>{}</b><span>{}</span></div>", rico(&comp.nome), rico(&comp.papel)));
            }
            h.push_str("</div></div>\n");
        }
        h.push_str("<figcaption>As camadas, de fora para dentro.</figcaption></figure>\n");
    }
    h.push_str("</header>\n");

    // Menu.
    h.push_str("<nav aria-label=\"Seções\"><div class=\"wrap scroll\">");
    if !r.o_que_e.is_empty() {
        h.push_str("<a href=\"#o-que-e\">O que é</a>");
    }
    for f in &r.fluxos {
        h.push_str(&format!("<a href=\"#{}\">{}</a>", ancora(&f.id), esc(&f.nome)));
    }
    h.push_str("<a href=\"#regras\">Regras</a><a href=\"#positivos\">Pontos positivos</a><a href=\"#atencao\">Atenção</a><a href=\"#prioridades\">Prioridades</a></div></nav>\n<main>\n");

    if !r.o_que_e.is_empty() {
        h.push_str("<section id=\"o-que-e\"><div class=\"wrap\"><h2>O que o sistema faz</h2><div class=\"cols\">");
        for p in &r.o_que_e {
            h.push_str(&format!("<p class=\"lead\">{}</p>", rico(p)));
        }
        h.push_str("</div></div></section>\n");
    }

    // Um fluxograma por fluxo.
    for f in &r.fluxos {
        h.push_str(&format!(
            "<section id=\"{}\"><div class=\"wrap\"><h2>{}: {}</h2>\n<div class=\"legend\"><span><i class=\"lt\"></i>início e fim</span><span><i class=\"lq\"></i>decisão (segue = sim)</span><span><i class=\"lr\"></i>risco, com link para a análise</span></div>\n<div class=\"fg\"><ol class=\"flow\">",
            ancora(&f.id),
            esc(&f.nome),
            rico(&f.titulo)
        ));
        for p in &f.passos {
            let classe = match p.tipo.as_str() {
                "inicio" | "fim" => "t",
                "decisao" => "q",
                "risco" => "r",
                _ => "",
            };
            let onde = if p.onde.is_empty() { String::new() } else { format!("<span class=\"w\">{}</span>", esc(&p.onde)) };
            let senao = if p.tipo == "decisao" && !p.senao.is_empty() { format!("<span class=\"no\">não → {}</span>", rico(&p.senao)) } else { String::new() };
            let bandeira = if p.tipo == "risco" && !p.risco.is_empty() {
                let titulo = r.atencao.iter().find(|a| a.id == p.risco).map(|a| a.titulo.clone()).unwrap_or_else(|| p.risco.clone());
                format!("<a class=\"flag\" href=\"#{}\">risco: {}</a>", ancora(&p.risco), esc(&titulo))
            } else {
                String::new()
            };
            h.push_str(&format!("<li class=\"{classe}\"><div>{}{senao}{onde}{bandeira}</div></li>", rico(&p.texto)));
        }
        h.push_str("</ol>\n<div class=\"notes\">");
        if !f.regras.is_empty() {
            h.push_str("<h3>Regras de negócio</h3><ul class=\"regras\">");
            for rg in &f.regras {
                h.push_str(&format!("<li>{}<span class=\"w\">{} · {}</span></li>", rico(&rg.regra), esc(&rg.onde), rico(&rg.garantida_por)));
            }
            h.push_str("</ul>");
        }
        if !f.observar.is_empty() {
            h.push_str("<h3>O que observar</h3><ul>");
            for o in &f.observar {
                h.push_str(&format!("<li>{}</li>", rico(o)));
            }
            h.push_str("</ul>");
        }
        h.push_str("</div></div></div></section>\n");
    }

    // Todas as regras numa tabela.
    h.push_str("<section id=\"regras\"><div class=\"wrap\"><h2>Todas as regras de negócio</h2><div class=\"scroll\"><table><thead><tr><th>Fluxo</th><th>Regra</th><th>Onde</th><th>Garantida por</th></tr></thead><tbody>");
    for f in &r.fluxos {
        for rg in &f.regras {
            h.push_str(&format!("<tr><td>{}</td><td>{}</td><td><code>{}</code></td><td>{}</td></tr>", esc(&f.nome), rico(&rg.regra), esc(&rg.onde), rico(&rg.garantida_por)));
        }
    }
    h.push_str("</tbody></table></div></div></section>\n");

    h.push_str("<section id=\"positivos\"><div class=\"wrap\"><h2>O que está bom</h2><div class=\"pts\">");
    for p in &r.positivos {
        h.push_str(&format!("<article><h3>{}</h3><p>{}</p><p class=\"ref\">{}</p></article>", rico(&p.titulo), rico(&p.texto), esc(&p.onde)));
    }
    h.push_str("</div></div></section>\n");

    h.push_str("<section id=\"atencao\" class=\"neg\"><div class=\"wrap\"><h2>O que precisa de atenção</h2>");
    for a in &r.atencao {
        let sev = match a.gravidade.as_str() {
            "alta" => "a",
            "media" => "m",
            _ => "b",
        };
        h.push_str(&format!(
            "<article id=\"{}\"><div class=\"sev {sev}\">gravidade {}<br><span class=\"ref\">{}</span></div><div><h3>{}</h3><p>{}</p><p class=\"ref\">{}</p></div></article>",
            ancora(&a.id),
            esc(&a.gravidade),
            esc(&a.categoria),
            rico(&a.titulo),
            rico(&a.texto),
            esc(&a.onde)
        ));
    }
    h.push_str("</div></section>\n");

    h.push_str("<section id=\"prioridades\"><div class=\"wrap\"><h2>Por onde começar</h2><ol class=\"steps\">");
    for p in &r.prioridades {
        h.push_str(&format!("<li>{}</li>", rico(p)));
    }
    h.push_str(&format!("</ol></div></section>\n</main>\n<footer class=\"wrap\">{}</footer>\n</body>\n</html>\n", esc(rodape)));
    h
}

/// O CSS do relatório (claro e escuro pelo sistema). Inspirado no
/// `fluxograma-e-analise.html`: etiqueta vermelha, títulos com serifa, fluxos
/// em lista vertical.
const CSS: &str = r#"
:root{color-scheme:light dark;--bg:light-dark(#fff,#10191e);--ink:light-dark(#121212,#e6edf1);--mute:light-dark(#56616a,#9eb1bc);
--red:light-dark(#e3120b,#ff5b50);--slate:light-dark(#2e6f8e,#74b4d3);--panel:light-dark(#e3ecf0,#1d313c);--rule:light-dark(#d3dbe0,#2c3d47);
--serif:"Source Serif 4",Georgia,serif;--mono:ui-monospace,"Cascadia Code",Consolas,monospace}
*{box-sizing:border-box;min-width:0}
body{margin:0;background:var(--bg);color:var(--ink);font:16px/1.55 Inter,"Segoe UI",system-ui,sans-serif}
code{font:.88em/1.4 var(--mono);overflow-wrap:anywhere;font-variant-ligatures:none}
.wrap{max-width:1180px;margin:0 auto;padding:0 20px}
h1,h2,h3{font-family:var(--serif);font-weight:600;line-height:1.1;margin:0}
h1{font-size:clamp(30px,5vw,50px);max-width:24ch;margin:24px 0 20px}
h2{font-size:clamp(24px,3.2vw,34px);margin-bottom:14px;max-width:34ch}
h3{font-size:19px;margin:0 0 6px}
p{margin:0 0 12px}
.tab{display:inline-block;background:var(--red);color:#fff;font-weight:700;font-size:15px;padding:12px 16px 10px}
.top{display:grid;grid-template-columns:minmax(0,1.3fr) minmax(0,1fr);gap:24px 48px;align-items:end;margin-bottom:28px}
.dek{font-size:18px;max-width:64ch;margin:0}
.figs{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));border-top:3px solid var(--ink)}
.figs div{padding:12px 0;border-bottom:1px solid var(--rule)}
.figs b{display:block;font:600 34px/1 var(--serif)}
.figs span{color:var(--mute);font-size:14px}
.camadas{margin:0 0 32px;border-top:1px solid var(--rule)}
.camada{display:grid;grid-template-columns:180px 1fr;gap:16px;padding:12px 0;border-bottom:1px solid var(--rule)}
.camada .rot{font:600 14px var(--mono);color:var(--slate);padding-top:6px}
.comps{display:flex;flex-wrap:wrap;gap:8px}
.comp{background:var(--panel);padding:8px 12px;border-radius:4px;max-width:320px}
.comp b{display:block;font-size:15px}.comp span{font-size:13px;color:var(--mute)}
figcaption{color:var(--mute);font-size:14px;margin-top:8px}
nav{position:sticky;top:0;z-index:2;background:var(--bg);border-top:1px solid var(--rule);border-bottom:1px solid var(--rule)}
nav .wrap{display:flex;gap:4px;overflow-x:auto}
nav a{padding:12px 10px;white-space:nowrap;text-decoration:none;color:var(--mute);font-size:14px}
nav a:hover{color:var(--ink)}
section{padding:44px 0;border-bottom:1px solid var(--rule)}
html{scroll-padding-top:60px}
.cols{display:grid;grid-template-columns:1fr 1fr;gap:24px}
.lead{font-size:17px}
.legend{display:flex;flex-wrap:wrap;gap:18px;color:var(--mute);font-size:14px;margin-bottom:16px}
.legend i{display:inline-block;width:14px;height:14px;margin-right:6px;vertical-align:-2px;border:1px solid var(--ink)}
.legend .lt{background:var(--ink);border-radius:7px}.legend .lq{border-style:dashed}.legend .lr{border:2px solid var(--red)}
.fg{display:grid;grid-template-columns:minmax(0,1.4fr) minmax(0,1fr);gap:32px;align-items:start}
.flow{list-style:none;margin:0;padding:0;counter-reset:passo}
.flow li{position:relative;margin:0 0 14px 22px;padding:10px 14px;border:1px solid var(--rule);background:var(--bg);border-radius:4px}
.flow li::before{content:"";position:absolute;left:-14px;top:-15px;bottom:-15px;border-left:2px solid var(--rule)}
.flow li:first-child::before{top:50%}.flow li:last-child::before{bottom:50%}
.flow li.t{background:var(--ink);color:var(--bg);border-color:var(--ink);border-radius:22px;font-weight:600}
.flow li.t code{color:inherit}
.flow li.q{border-style:dashed;border-color:var(--ink)}
.flow li.q::after{content:"?";position:absolute;right:10px;top:8px;font:700 16px var(--serif);color:var(--mute)}
.flow li.r{border:2px solid var(--red)}
.flow .no{display:block;color:var(--red);font-size:14px;margin-top:4px}
.flow .w,.regras .w{display:block;font:12px var(--mono);color:var(--mute);margin-top:4px}
.flag{display:inline-block;margin-top:6px;font-size:13px;color:var(--red);font-weight:600}
.notes{background:var(--panel);padding:16px 18px;border-radius:4px}
.notes ul{margin:0 0 14px;padding-left:18px}.notes li{margin-bottom:6px}
.regras{list-style:none;padding:0!important}.regras li{border-bottom:1px solid var(--rule);padding-bottom:6px}
.scroll{overflow-x:auto}
table{width:100%;border-collapse:collapse;font-size:15px}
th,td{text-align:left;padding:9px 10px;border-bottom:1px solid var(--rule);vertical-align:top}
th{font-size:13px;color:var(--mute);font-weight:600}
.pts{display:grid;grid-template-columns:repeat(auto-fill,minmax(300px,1fr));gap:20px}
.pts article{border-top:3px solid var(--slate);padding-top:12px}
.ref{color:var(--mute);font:13px var(--mono)}
.neg article{display:grid;grid-template-columns:150px 1fr;gap:20px;padding:18px 0;border-top:1px solid var(--rule)}
.sev{font-weight:700;font-size:14px;text-transform:uppercase;letter-spacing:.04em}
.sev.a{color:var(--red)}.sev.m{color:var(--slate)}.sev.b{color:var(--mute)}
.steps{padding-left:22px;font-size:17px}.steps li{margin-bottom:10px}
footer{padding:28px 20px 48px;color:var(--mute);font-size:14px}
@media (max-width:860px){.top,.fg,.cols{grid-template-columns:1fr}.camada{grid-template-columns:1fr}.neg article{grid-template-columns:1fr}}
"#;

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
