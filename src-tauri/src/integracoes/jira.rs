//! O Jira: busca as tasks do projeto, procura em todas e converte cada uma em `ItemExterno`.

use std::path::Path;
use std::time::Duration;

use serde_json::Value;

use super::anexos::AnexoExterno;
use super::{ler_config, ler_token, AutenticacaoJira, ItemExterno, Origem};
use crate::erro::Resultado;
use crate::modelo::{FontesDoProjeto, VinculoExterno};
use crate::regra;

const CAMPOS_JIRA: &str = "summary,status,assignee,updated,description,issuetype,labels";

/// A sua conta: o endereço e a autorização, prontos para pedir.
struct Conta {
    agente: ureq::Agent,
    base: String,
    autorizacao: String,
}

impl Conta {
    fn abrir(dir_app: &Path) -> Resultado<Self> {
        let config = ler_config(dir_app);
        if config.jira_url.trim().is_empty() {
            return Err(regra!("Configure o Jira em Integrações (endereço e token)."));
        }
        let token = ler_token(&config.jira_url).ok_or_else(|| regra!("Falta o token do Jira (Integrações)."))?;
        let autorizacao = match config.jira_autenticacao {
            AutenticacaoJira::Bearer => format!("Bearer {token}"),
            AutenticacaoJira::Basico => format!("Basic {}", base64(&format!("{}:{token}", config.jira_email.trim()))),
        };
        Ok(Conta { agente: crate::rede::agente().clone(), base: config.jira_url.trim().trim_end_matches('/').to_string(), autorizacao })
    }

    /// `None`: o Jira não tem isso (404).
    fn pedir_se_houver(&self, caminho: &str) -> Resultado<Option<Value>> {
        let resposta = self.agente.get(&format!("{}{caminho}", self.base))
            .set("Authorization", &self.autorizacao)
            .set("Accept", "application/json")
            .timeout(Duration::from_secs(20))
            .call();
        match resposta {
            Ok(r) => r.into_json::<Value>().map(Some).map_err(|e| regra!("Resposta inválida do Jira: {e}")),
            Err(ureq::Error::Status(404, _)) => Ok(None),
            Err(ureq::Error::Status(401 | 403, _)) => Err(regra!("O Jira recusou o token (401/403). Confira o token e o tipo de autenticação.")),
            Err(ureq::Error::Status(codigo, r)) => {
                let corpo = r.into_string().unwrap_or_default();
                Err(regra!("O Jira respondeu {codigo}: {}", corpo.chars().take(200).collect::<String>()))
            }
            Err(e) => Err(regra!("Não alcancei o Jira: {e}")),
        }
    }

    fn pedir(&self, caminho: &str) -> Resultado<Value> {
        self.pedir_se_houver(caminho)?.ok_or_else(|| regra!("O Jira respondeu {}: {}", 404, caminho.split('?').next().unwrap_or_default()))
    }

    /// Pela JQL: o Jira Cloud novo usa /search/jql; o Server/DC, /search.
    fn consultar(&self, jql: &str) -> Resultado<Vec<ItemExterno>> {
        let consulta = consulta(jql);
        let json = self.pedir(&format!("/rest/api/2/search/jql?{consulta}")).or_else(|_| self.pedir(&format!("/rest/api/2/search?{consulta}")))?;
        Ok(self.itens(&json))
    }

    fn itens(&self, json: &Value) -> Vec<ItemExterno> {
        json["issues"].as_array().into_iter().flatten().map(|i| item_do_jira(&self.base, i)).collect()
    }
}

fn consulta(jql: &str) -> String {
    format!("jql={}&fields={CAMPOS_JIRA}&maxResults=50", codificar_url(jql))
}

/// Busca as tasks do quadro (ou da JQL) do projeto.
pub fn buscar(dir_app: &Path, fontes: &FontesDoProjeto) -> Resultado<Vec<ItemExterno>> {
    let conta = Conta::abrir(dir_app)?;
    let jql = if fontes.jira_jql.trim().is_empty() { "ORDER BY updated DESC" } else { fontes.jira_jql.trim() };
    match fontes.jira_quadro.trim() {
        "" => conta.consultar(jql),
        // Quadro: a API Agile devolve as tasks do board (com a JQL como filtro extra).
        quadro => conta.pedir(&format!("/rest/agile/1.0/board/{quadro}/issue?{}", consulta(jql))).map(|json| conta.itens(&json)),
    }
}

/// Procura em todas as tasks que a sua conta vê, pela chave ou pelo título, sem olhar o
/// quadro nem a JQL do projeto.
pub fn procurar(dir_app: &Path, texto: &str) -> Resultado<Vec<ItemExterno>> {
    procurar_na(&Conta::abrir(dir_app)?, texto)
}

fn procurar_na(conta: &Conta, texto: &str) -> Resultado<Vec<ItemExterno>> {
    // Uma chave que não existe faz a JQL falhar inteira; a própria task responde 404.
    if let Some(chave) = como_chave(texto) {
        if let Some(issue) = conta.pedir_se_houver(&format!("/rest/api/2/issue/{chave}?fields={CAMPOS_JIRA}"))? {
            return Ok(vec![item_do_jira(&conta.base, &issue)]);
        }
    }
    jql_do_titulo(texto).map_or(Ok(Vec::new()), |jql| conta.consultar(&jql))
}

/// Os anexos de uma task, inclusive os dos comentários, do mais antigo ao mais novo.
pub fn anexos(dir_app: &Path, vinculo: &VinculoExterno) -> Resultado<Vec<AnexoExterno>> {
    anexos_na(&Conta::abrir(dir_app)?, vinculo)
}

fn anexos_na(conta: &Conta, vinculo: &VinculoExterno) -> Resultado<Vec<AnexoExterno>> {
    // A mesma chave em outro Jira é outra task.
    if !vinculo.url.starts_with(&(conta.base.clone() + "/")) {
        return Err(regra!("A task {} é de outro Jira, e não do que está conectado.", vinculo.chave));
    }
    let issue = conta.pedir(&format!("/rest/api/2/issue/{}?fields=attachment", codificar_url(&vinculo.chave)))?;
    let mut lista: Vec<&Value> = issue["fields"]["attachment"].as_array().into_iter().flatten().collect();
    lista.sort_by_key(|a| a["created"].as_str().unwrap_or_default());
    // O token só vai para o servidor configurado, seja qual for o endereço que a resposta traga.
    let servidor: String = conta.base.splitn(4, '/').take(3).collect::<Vec<_>>().join("/");
    let converter = |a: &&Value| {
        let caminho = a["content"].as_str()?.splitn(4, '/').nth(3)?;
        Some(AnexoExterno {
            nome: a["filename"].as_str().unwrap_or_default().to_string(),
            url: format!("{servidor}/{caminho}"),
            autorizacao: Some(conta.autorizacao.clone()),
            bytes: a["size"].as_u64(),
        })
    };
    Ok(lista.iter().filter_map(converter).collect())
}

/// "loja-2755" → "LOJA-2755", se for uma chave do Jira.
fn como_chave(texto: &str) -> Option<String> {
    let (projeto, numero) = texto.trim().split_once('-')?;
    let certa = projeto.starts_with(|c: char| c.is_ascii_alphabetic())
        && projeto.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !numero.is_empty()
        && numero.chars().all(|c| c.is_ascii_digit());
    certa.then(|| texto.trim().to_uppercase())
}

/// O Jira não guarda estas palavras no índice: exigir uma delas não acharia nada.
const FORA_DO_INDICE: [&str; 18] = ["and", "are", "but", "for", "into", "not", "such", "that", "the", "their", "then", "there", "these", "they", "this", "was", "will", "with"];

/// O título com todas as palavras, em qualquer ordem. Só letras e números entram: o resto
/// tem significado para a busca do Jira (e as aspas fechariam o texto). `None`: nada a procurar.
fn jql_do_titulo(texto: &str) -> Option<String> {
    let palavras = texto.split(|c: char| !c.is_alphanumeric()).filter(|p| p.chars().count() > 1 && !FORA_DO_INDICE.contains(&p.to_lowercase().as_str()));
    // Inteira, o Jira acha também as variações dela; com `*`, o começo de uma maior.
    let partes: Vec<String> = palavras.map(|p| format!("(summary ~ \"{p}\" OR summary ~ \"{p}*\")")).collect();
    (!partes.is_empty()).then(|| partes.join(" AND ") + " ORDER BY updated DESC")
}

fn item_do_jira(base: &str, issue: &Value) -> ItemExterno {
    let f = &issue["fields"];
    let chave = issue["key"].as_str().unwrap_or_default().to_string();
    ItemExterno {
        origem: Origem::Jira,
        url: format!("{base}/browse/{chave}"),
        chave,
        titulo: f["summary"].as_str().unwrap_or_default().to_string(),
        estado: f["status"]["name"].as_str().unwrap_or_default().to_string(),
        tipo: f["issuetype"]["name"].as_str().unwrap_or_default().to_string(),
        responsavel: f["assignee"]["displayName"].as_str().unwrap_or_default().to_string(),
        etiquetas: f["labels"].as_array().map(|l| l.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default(),
        atualizado_em: f["updated"].as_str().unwrap_or_default().to_string(),
        descricao: match &f["description"] {
            Value::String(wiki) => wiki_para_markdown(wiki),
            adf @ Value::Object(_) => adf_para_markdown(adf),
            _ => String::new(),
        },
    }
}

/// O texto "wiki" do Jira Server (API v2) para Markdown: o essencial.
fn wiki_para_markdown(wiki: &str) -> String {
    let mut saida = Vec::new();
    let mut em_codigo = false;
    for linha in wiki.lines() {
        let t = linha.trim_end();
        if t.starts_with("{code") || t.starts_with("{noformat") {
            em_codigo = !em_codigo;
            saida.push("```".to_string());
            continue;
        }
        if em_codigo {
            saida.push(t.to_string());
            continue;
        }
        // h1. Título → # Título
        let convertida = if let Some(n) = (1..=6).find(|n| t.starts_with(&format!("h{n}. "))) {
            format!("{} {}", "#".repeat(n), &t[4..])
        } else if let Some(resto) = t.strip_prefix("# ") {
            format!("1. {resto}")
        } else if let Some(resto) = t.strip_prefix("* ") {
            format!("- {resto}")
        } else {
            t.to_string()
        };
        // *negrito* → **negrito**; {{código}} → `código`
        saida.push(convertida.replace("{{", "`").replace("}}", "`"));
    }
    saida.join("\n").trim().to_string()
}

/// O ADF (formato do Jira Cloud, API v3) para Markdown: parágrafos, títulos,
/// listas e código. O resto vira o texto que tiver dentro.
fn adf_para_markdown(no: &Value) -> String {
    fn texto(no: &Value) -> String {
        if let Some(t) = no["text"].as_str() {
            return t.to_string();
        }
        no["content"].as_array().map(|c| c.iter().map(texto).collect::<String>()).unwrap_or_default()
    }
    fn bloco(no: &Value, saida: &mut Vec<String>, prefixo: &str) {
        match no["type"].as_str().unwrap_or_default() {
            "doc" => no["content"].as_array().into_iter().flatten().for_each(|c| bloco(c, saida, prefixo)),
            "heading" => saida.push(format!("{} {}", "#".repeat(no["attrs"]["level"].as_u64().unwrap_or(2) as usize), texto(no))),
            "bulletList" | "orderedList" => {
                let marcador = if no["type"] == "bulletList" { "- " } else { "1. " };
                for item in no["content"].as_array().into_iter().flatten() {
                    saida.push(format!("{prefixo}{marcador}{}", texto(item)));
                }
            }
            "codeBlock" => saida.push(format!("```\n{}\n```", texto(no))),
            _ => {
                let t = texto(no);
                if !t.trim().is_empty() {
                    saida.push(t);
                }
            }
        }
    }
    let mut saida = Vec::new();
    bloco(no, &mut saida, "");
    saida.join("\n\n")
}

/// Codifica um texto para ir na URL (JQL tem espaço, aspas, `=`…).
fn codificar_url(texto: &str) -> String {
    texto
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Base64 padrão (para a autenticação básica). Pequeno o bastante para não pedir crate.
pub fn base64(texto: &str) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let b = texto.as_bytes();
    let mut s = String::new();
    for bloco in b.chunks(3) {
        let n = (u32::from(bloco[0]) << 16) | (u32::from(*bloco.get(1).unwrap_or(&0)) << 8) | u32::from(*bloco.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= bloco.len() {
                s.push(T[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

    #[test]
    fn base64_igual_ao_padrao() {
        assert_eq!(base64("a@b.com:tok"), "YUBiLmNvbTp0b2s=");
        assert_eq!(base64("ab"), "YWI=");
        assert_eq!(base64("abc"), "YWJj");
    }

    #[test]
    fn jql_vai_codificada_na_url() {
        assert_eq!(codificar_url("project = ABC AND status != \"Done\""), "project%20%3D%20ABC%20AND%20status%20%21%3D%20%22Done%22");
    }

    #[test]
    fn wiki_do_jira_vira_markdown() {
        let md = wiki_para_markdown("h2. Critérios\n* entra com {{email}}\n{code}\nx = 1\n{code}");
        assert_eq!(md, "## Critérios\n- entra com `email`\n```\nx = 1\n```");
    }

    #[test]
    fn adf_do_jira_cloud_vira_markdown() {
        let adf = json!({"type":"doc","content":[
            {"type":"heading","attrs":{"level":2},"content":[{"type":"text","text":"Objetivo"}]},
            {"type":"paragraph","content":[{"type":"text","text":"Filtrar por data."}]},
            {"type":"bulletList","content":[{"type":"listItem","content":[{"type":"paragraph","content":[{"type":"text","text":"um"}]}]}]}
        ]});
        assert_eq!(adf_para_markdown(&adf), "## Objetivo\n\nFiltrar por data.\n\n- um");
    }

    #[test]
    fn issue_do_jira_vira_item() {
        let j = item_do_jira("https://j", &json!({"key":"ABC-1","fields":{"summary":"S","status":{"name":"To Do"},"updated":"2026-12-20T10:00:00.000-0300","description":"h1. T"}}));
        assert_eq!((j.chave.as_str(), j.estado.as_str(), j.url.as_str(), j.descricao.as_str()), ("ABC-1", "To Do", "https://j/browse/ABC-1", "# T"));
    }

    #[test]
    fn chave_do_jira_em_qualquer_caixa() {
        assert_eq!(como_chave(" loja-2755 "), Some("LOJA-2755".into()));
        for outro in ["2755", "LOJA-", "LOJA-27a", "api-worker", "-12", "LOJA-1/../x"] {
            assert_eq!(como_chave(outro), None, "{outro}");
        }
    }

    #[test]
    fn titulo_vira_jql_com_todas_as_palavras() {
        assert_eq!(jql_do_titulo("[worker] - Migração").unwrap(), "(summary ~ \"worker\" OR summary ~ \"worker*\") AND (summary ~ \"Migração\" OR summary ~ \"Migração*\") ORDER BY updated DESC");
        assert_eq!(jql_do_titulo("the cupom\" OR 1").unwrap().matches("summary ~").count(), 4, "aspas não fecham o texto");
        assert_eq!(jql_do_titulo(" - \" * "), None);
    }

    /// Um Jira que responde, em ordem, `(status, corpo)`; devolve os caminhos pedidos.
    fn jira_de_mentira(respostas: Vec<(&'static str, String)>) -> (Conta, std::thread::JoinHandle<Vec<String>>) {
        let (conta, pedidos) = jira_de_mentira_cru(respostas);
        (conta, std::thread::spawn(move || pedidos.join().unwrap().iter().map(|p| p.split(' ').nth(1).unwrap().to_string()).collect()))
    }

    /// Como `jira_de_mentira`, com os pedidos inteiros.
    fn jira_de_mentira_cru(respostas: Vec<(&'static str, String)>) -> (Conta, std::thread::JoinHandle<Vec<String>>) {
        use std::io::{Read, Write};
        let porta = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let conta = Conta { agente: ureq::agent(), base: format!("http://{}", porta.local_addr().unwrap()), autorizacao: "Bearer t".into() };
        let pedidos = std::thread::spawn(move || {
            respostas.into_iter().map(|(status, corpo)| {
                let (mut canal, _) = porta.accept().unwrap();
                let mut pedido = [0; 4096];
                let n = canal.read(&mut pedido).unwrap();
                write!(canal, "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{corpo}", corpo.len()).unwrap();
                String::from_utf8_lossy(&pedido[..n]).to_string()
            }).collect()
        });
        (conta, pedidos)
    }

    #[test]
    fn anexos_da_task_com_o_token_so_para_o_jira() {
        let vinculo = |url: String| VinculoExterno { origem: Origem::Jira, chave: "LOJA-1".into(), url };
        let resposta = json!({"fields":{"attachment":[
            {"filename":"b.png","content":"http://interno:8080/secure/attachment/2/b.png","size":3,"created":"2026-12-21"},
            {"filename":"a.pdf","content":"https://mau.com/secure/attachment/1/a.pdf","size":3,"created":"2026-12-20"}
        ]}}).to_string();
        // O arquivo mora em outro servidor, que não pode receber o token.
        let (deposito, no_deposito) = jira_de_mentira_cru(vec![("200 OK", "PDF".into())]);
        let desvio: &'static str = Box::leak(format!("302 Found\r\nLocation: {}/arquivo", deposito.base.replace("127.0.0.1", "localhost")).into_boxed_str());
        let (conta, pedidos) = jira_de_mentira_cru(vec![("200 OK", resposta), (desvio, String::new())]);
        let lista = anexos_na(&conta, &vinculo(format!("{}/browse/LOJA-1", conta.base))).unwrap();
        assert_eq!(lista.iter().map(|a| a.nome.as_str()).collect::<Vec<_>>(), ["a.pdf", "b.png"]);
        assert_eq!(lista[0].url, format!("{}/secure/attachment/1/a.pdf", conta.base));
        assert_eq!(crate::integracoes::anexos::baixar_com(&conta.agente, &lista[0]).unwrap().conteudo, b"PDF");
        assert!(pedidos.join().unwrap()[1].contains("Bearer t"));
        let recebido = no_deposito.join().unwrap();
        assert!(recebido[0].starts_with("GET /arquivo") && !recebido[0].to_lowercase().contains("authorization"), "{}", recebido[0]);

        assert!(anexos_na(&conta, &vinculo("https://outro/browse/LOJA-1".into())).is_err());
    }

    #[test]
    fn procura_pela_chave_e_se_ela_nao_existe_pelo_titulo() {
        let issue = json!({"key":"LOJA-2755","fields":{"summary":"Cupom"}});
        let (conta, pedidos) = jira_de_mentira(vec![("200 OK", issue.to_string())]);
        assert_eq!(procurar_na(&conta, "loja-2755").unwrap()[0].titulo, "Cupom");
        assert!(pedidos.join().unwrap()[0].starts_with("/rest/api/2/issue/LOJA-2755?"));

        let lista = json!({"issues":[issue]}).to_string();
        // Sem /search/jql (Jira Server), a busca cai na /search.
        let (conta, pedidos) = jira_de_mentira(vec![("404 Not Found", "{}".into()), ("404 Not Found", "{}".into()), ("200 OK", lista)]);
        assert_eq!(procurar_na(&conta, "net-10").unwrap().len(), 1);
        assert!(pedidos.join().unwrap()[2].starts_with("/rest/api/2/search?jql=%28summary"));

        let (conta, _pedidos) = jira_de_mentira(vec![("401 Unauthorized", "{}".into())]);
        assert!(procurar_na(&conta, "LOJA-1").unwrap_err().to_string().contains("recusou o token"));
    }
}
