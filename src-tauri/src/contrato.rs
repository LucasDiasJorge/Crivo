//! O contrato da API (OpenAPI 3 ou Swagger 2) antes e depois da task: o que quebra
//! quem já usa a API. Sem IA: lê os dois arquivos e compara.
//!
//! Quebra: tirar um caminho, um método ou uma resposta de sucesso; exigir um campo ou
//! um parâmetro que antes não era exigido; tirar um campo da resposta; mudar um tipo;
//! tirar um valor aceito. Acrescentar não quebra.
//!
//! O lado importa: num **pedido**, tirar um campo é aceitar menos dados (não acusa);
//! numa **resposta**, é entregar menos (acusa).

use std::collections::BTreeSet;

use serde_json::{Map, Value};

use crate::erro::Resultado;
use crate::regra;

const METODOS: &[&str] = &["get", "put", "post", "delete", "options", "head", "patch", "trace"];
/// Um schema pode apontar para si mesmo (uma árvore): para aqui.
const FUNDO: usize = 8;

#[derive(Clone, Copy, PartialEq)]
enum Lado {
    Pedido,
    Resposta,
}

/// Lê um OpenAPI em JSON ou YAML.
pub fn ler(texto: &str) -> Resultado<Value> {
    let texto = texto.trim_start_matches('\u{feff}');
    let valor: Value = if texto.trim_start().starts_with('{') { serde_json::from_str(texto)? } else { serde_yaml_ng::from_str(texto).map_err(|e| regra!("YAML inválido: {e}"))? };
    if !valor["paths"].is_object() {
        return Err(regra!("não parece um OpenAPI (falta `paths`)"));
    }
    Ok(valor)
}

/// O que a versão nova quebra de quem usava a antiga.
pub fn quebras(antes: &Value, depois: &Value) -> Vec<String> {
    let mut c = Comparacao { antes, depois, achados: BTreeSet::new() };
    let (a, d) = (caminhos(antes), caminhos(depois));
    for (chave, (caminho, item_a)) in &a {
        let Some((_, item_d)) = d.iter().find(|(k, _)| k == chave).map(|(_, v)| v) else {
            c.achar(format!("{caminho}: o caminho saiu"));
            continue;
        };
        for metodo in METODOS.iter().filter(|m| item_a[**m].is_object()) {
            let onde = format!("{} {caminho}", metodo.to_uppercase());
            if item_d[*metodo].is_object() {
                c.operacao(&onde, item_a, item_d, metodo);
            } else {
                c.achar(format!("{onde}: o método saiu"));
            }
        }
    }
    c.achados.into_iter().collect()
}

/// `/clientes/{id}` e `/clientes/{clienteId}` são o mesmo caminho.
fn caminhos(api: &Value) -> Vec<(String, (&String, &Value))> {
    let sem_nome = |c: &str| c.split('/').map(|p| if p.starts_with('{') { "{}" } else { p }).collect::<Vec<_>>().join("/");
    api["paths"].as_object().into_iter().flatten().map(|(c, v)| (sem_nome(c), (c, v))).collect()
}

struct Comparacao<'a> {
    antes: &'a Value,
    depois: &'a Value,
    achados: BTreeSet<String>,
}

impl<'a> Comparacao<'a> {
    fn achar(&mut self, texto: String) {
        self.achados.insert(texto);
    }

    fn operacao(&mut self, onde: &str, item_a: &Value, item_d: &Value, metodo: &str) {
        let (op_a, op_d) = (&item_a[metodo], &item_d[metodo]);
        let (pa, pd) = (parametros(self.antes, item_a, op_a), parametros(self.depois, item_d, op_d));
        for (chave, p) in &pd {
            let nome = chave.1.as_str();
            let antigo = pa.iter().find(|(k, _)| k == chave).map(|(_, v)| *v);
            // No caminho, o nome é só daqui: `{id}` pode virar `{clienteId}`.
            if p["required"] == true && chave.0 != "path" && chave.0 != "body" && antigo.map_or(true, |a| a["required"] != true) {
                self.achar(format!("{onde}: o parâmetro {nome} agora é obrigatório"));
            }
            if let Some(a) = antigo {
                // No Swagger 2, o tipo fica no próprio parâmetro.
                self.schema(&format!("{onde}: {nome}"), schema_do_parametro(a), schema_do_parametro(p), Lado::Pedido, 0);
            }
        }
        self.corpo(onde, resolver(self.antes, &op_a["requestBody"]), resolver(self.depois, &op_d["requestBody"]));
        self.respostas(onde, &op_a["responses"], &op_d["responses"]);
    }

    fn corpo(&mut self, onde: &str, a: &Value, d: &Value) {
        if d["required"] == true && a["required"] != true {
            self.achar(format!("{onde}: o corpo do pedido agora é obrigatório"));
        }
        self.conteudo(&format!("{onde}: pedido"), a, d, Lado::Pedido);
    }

    fn respostas(&mut self, onde: &str, a: &Value, d: &Value) {
        for (codigo, resposta) in a.as_object().into_iter().flatten().filter(|(c, _)| c.starts_with('2')) {
            match d.get(codigo) {
                None => self.achar(format!("{onde}: a resposta {codigo} saiu")),
                Some(nova) => self.conteudo(&format!("{onde}: resposta {codigo}"), resolver(self.antes, resposta), resolver(self.depois, nova), Lado::Resposta),
            }
        }
    }

    fn conteudo(&mut self, onde: &str, a: &Value, d: &Value, lado: Lado) {
        if a["schema"].is_object() && d["schema"].is_object() {
            return self.schema(onde, &a["schema"], &d["schema"], lado, 0); // Swagger 2
        }
        for (tipo, midia) in a["content"].as_object().into_iter().flatten() {
            match d["content"].get(tipo) {
                Some(nova) => self.schema(onde, &midia["schema"], &nova["schema"], lado, 0),
                None if d["content"].is_object() => self.achar(format!("{onde}: o formato {tipo} saiu")),
                None => {}
            }
        }
    }

    fn schema(&mut self, onde: &str, a: &Value, d: &Value, lado: Lado, fundo: usize) {
        if fundo > FUNDO {
            return;
        }
        let (a, d) = (resolver(self.antes, a), resolver(self.depois, d));
        if let (Some(ta), Some(td)) = (tipos(a), tipos(d)) {
            // Num pedido, aceitar mais é seguro; numa resposta, entregar menos é seguro.
            // Um inteiro é um número: só um dos sentidos quebra.
            let cabe = |x: &str, em: &BTreeSet<String>| em.contains(x) || (x == "integer" && em.contains("number"));
            let quebrou = match lado {
                Lado::Pedido => ta.iter().any(|t| !cabe(t, &td)),
                Lado::Resposta => td.iter().any(|t| !cabe(t, &ta)),
            };
            if quebrou {
                let nomes = |t: &BTreeSet<String>| t.iter().cloned().collect::<Vec<_>>().join("|");
                return self.achar(format!("{onde} mudou de {} para {}", nomes(&ta), nomes(&td)));
            }
        }
        if let (Some(va), Some(vd)) = (a["enum"].as_array(), d["enum"].as_array()) {
            let (de, para) = if lado == Lado::Pedido { (va, vd) } else { (vd, va) };
            let fora: Vec<String> = de.iter().filter(|v| !para.contains(v)).map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string)).collect();
            if !fora.is_empty() {
                self.achar(if lado == Lado::Pedido { format!("{onde} não aceita mais {}", fora.join(", ")) } else { format!("{onde} pode vir com um valor novo: {}", fora.join(", ")) });
            }
        }
        if a["items"].is_object() && d["items"].is_object() {
            self.schema(&format!("{onde}[]"), &a["items"], &d["items"], lado, fundo + 1);
        }
        let (campos_a, campos_d) = (campos(self.antes, a, 0), campos(self.depois, d, 0));
        let (exige_a, exige_d) = (exigidos(self.antes, a, 0), exigidos(self.depois, d, 0));
        for (nome, campo) in &campos_a {
            match campos_d.get(nome) {
                Some(novo) => {
                    self.schema(&format!("{onde}.{nome}"), campo, novo, lado, fundo + 1);
                    if lado == Lado::Resposta && exige_a.contains(nome) && !exige_d.contains(nome) {
                        self.achar(format!("{onde}.{nome} pode não vir mais"));
                    }
                }
                None if lado == Lado::Resposta && !campos_d.is_empty() => self.achar(format!("{onde}.{nome} saiu")),
                None => {}
            }
        }
        if lado == Lado::Pedido && a.is_object() {
            for nome in exige_d.difference(&exige_a) {
                self.achar(format!("{onde}.{nome} agora é obrigatório"));
            }
        }
    }
}

fn schema_do_parametro(p: &Value) -> &Value {
    if p["schema"].is_object() { &p["schema"] } else { p }
}

/// Segue os `$ref` para dentro do próprio arquivo.
fn resolver<'a>(api: &'a Value, valor: &'a Value) -> &'a Value {
    let mut atual = valor;
    for _ in 0..FUNDO {
        let Some(alvo) = atual["$ref"].as_str().and_then(|r| r.strip_prefix('#')).and_then(|r| api.pointer(r)) else { break };
        atual = alvo;
    }
    atual
}

/// Os parâmetros do caminho e da operação: (onde vai, nome) → o parâmetro.
fn parametros<'a>(api: &'a Value, item: &'a Value, operacao: &'a Value) -> Vec<((String, String), &'a Value)> {
    let mut lista: Vec<((String, String), &Value)> = Vec::new();
    for p in [&item["parameters"], &operacao["parameters"]].into_iter().filter_map(Value::as_array).flatten() {
        let p = resolver(api, p);
        let onde = p["in"].as_str().unwrap_or_default().to_string();
        // No Swagger 2, o corpo é um parâmetro, e o nome dele não importa.
        let nome = if onde == "body" { "corpo" } else { p["name"].as_str().unwrap_or_default() };
        let chave = (onde, nome.to_string());
        lista.retain(|(k, _)| *k != chave);
        lista.push((chave, p));
    }
    lista
}

fn tipos(s: &Value) -> Option<BTreeSet<String>> {
    let mut t: BTreeSet<String> = match &s["type"] {
        Value::String(t) => [t.clone()].into(),
        Value::Array(v) => v.iter().filter_map(|t| t.as_str().map(str::to_string)).collect(),
        _ => return None,
    };
    if s["nullable"] == true {
        t.insert("null".into());
    }
    Some(t)
}

fn partes_de(s: &Value) -> impl Iterator<Item = &Value> {
    s["allOf"].as_array().into_iter().flatten()
}

fn campos<'a>(api: &'a Value, s: &'a Value, fundo: usize) -> Map<String, Value> {
    let mut todos = Map::new();
    if fundo > FUNDO {
        return todos;
    }
    for parte in partes_de(s) {
        todos.extend(campos(api, resolver(api, parte), fundo + 1));
    }
    todos.extend(s["properties"].as_object().cloned().unwrap_or_default());
    todos
}

fn exigidos(api: &Value, s: &Value, fundo: usize) -> BTreeSet<String> {
    let mut todos: BTreeSet<String> = s["required"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)).collect();
    if fundo <= FUNDO {
        for parte in partes_de(s) {
            todos.extend(exigidos(api, resolver(api, parte), fundo + 1));
        }
    }
    todos
}

#[cfg(test)]
mod testes {
    use super::*;

    const ANTES: &str = r##"
openapi: 3.0.0
paths:
  /clientes/{id}:
    get:
      parameters:
        - { name: id, in: path, required: true, schema: { type: integer } }
        - { name: ordem, in: query, schema: { type: string, enum: [nome, data] } }
      responses:
        200:
          content:
            application/json:
              schema: { $ref: "#/components/schemas/Cliente" }
    delete:
      responses: { 204: { description: ok } }
  /clientes:
    post:
      requestBody:
        content:
          application/json:
            schema:
              type: object
              required: [nome]
              properties: { nome: { type: string }, idade: { type: number } }
      responses: { "201": { description: ok } }
components:
  schemas:
    Cliente:
      type: object
      required: [nome]
      properties:
        nome: { type: string }
        email: { type: string }
        pai: { $ref: "#/components/schemas/Cliente" }
"##;

    fn comparar(troca: &[(&str, &str)]) -> Vec<String> {
        let depois = troca.iter().fold(ANTES.to_string(), |t, (de, para)| {
            assert!(t.contains(de), "{de}");
            t.replacen(de, para, 1)
        });
        quebras(&ler(ANTES).unwrap(), &ler(&depois).unwrap())
    }

    #[test]
    fn igual_ou_com_mais_coisa_nao_quebra() {
        assert!(comparar(&[]).is_empty());
        assert!(comparar(&[("/clientes/{id}", "/clientes/{clienteId}"), ("        email: { type: string }", "        email: { type: string }\n        fone: { type: string }"), ("[nome, data]", "[nome, data, cidade]")]).is_empty());
    }

    #[test]
    fn acha_o_que_quebra() {
        assert_eq!(comparar(&[("    delete:\n      responses: { 204: { description: ok } }\n", "")]), ["DELETE /clientes/{id}: o método saiu"]);
        assert_eq!(comparar(&[("  /clientes:", "  /pessoas:")]), ["/clientes: o caminho saiu"]);
        assert_eq!(comparar(&[("required: [nome]\n              properties: { nome", "required: [nome, idade]\n              properties: { nome")]), ["POST /clientes: pedido.idade agora é obrigatório"]);
        assert_eq!(comparar(&[("idade: { type: number }", "idade: { type: string }")]), ["POST /clientes: pedido.idade mudou de number para string"]);
        assert_eq!(comparar(&[("[nome, data]", "[nome]")]), ["GET /clientes/{id}: ordem não aceita mais data"]);
        assert_eq!(comparar(&[("in: query, schema", "in: query, required: true, schema")]), ["GET /clientes/{id}: o parâmetro ordem agora é obrigatório"]);
        // O campo saiu da resposta: também some de dentro do `pai`, que é o mesmo schema.
        assert!(comparar(&[("        email: { type: string }\n", "")]).contains(&"GET /clientes/{id}: resposta 200.email saiu".to_string()));
    }

    #[test]
    fn o_lado_importa() {
        // Aceitar menos campos no pedido não quebra; aceitar um número onde era inteiro, também não.
        assert!(comparar(&[(", idade: { type: number }", "")]).is_empty());
        assert!(comparar(&[("schema: { type: integer }", "schema: { type: number }")]).is_empty());
    }

    #[test]
    fn swagger_2_em_json() {
        let api = |obrigatorio: &str| {
            format!(r##"{{"swagger":"2.0","paths":{{"/a":{{"post":{{"parameters":[{{"in":"body","name":"b","schema":{{"$ref":"#/definitions/A"}}}}],"responses":{{"200":{{"schema":{{"$ref":"#/definitions/A"}}}}}}}}}}}},"definitions":{{"A":{{"type":"object","required":[{obrigatorio}],"properties":{{"x":{{"type":"string"}}}}}}}}}}"##)
        };
        assert_eq!(quebras(&ler(&api("")).unwrap(), &ler(&api("\"x\"")).unwrap()), ["POST /a: corpo.x agora é obrigatório"]);
        assert!(ler("a: 1").is_err());
    }
}
