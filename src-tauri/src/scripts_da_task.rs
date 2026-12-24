//! Os scripts que você pede no fim da task: um insert de configuração, uma carga,
//! um ajuste no banco. Usam o mesmo motor dos scripts do QA (`scripts.rs`), com
//! uma diferença: estes **mudam dados de verdade**. Por isso:
//!
//! - quem escreve (o Roteirista) não tem terminal nem recebe as variáveis: ele não
//!   consegue rodar o que escreveu;
//! - quem roda é você, com os argumentos do formulário, uma vez por clique;
//! - o app confere a sintaxe ao gravar e os argumentos antes de rodar;
//! - `simular` mostra o que o script faria, sem mudar nada (o contrato está na skill).

use std::collections::BTreeMap;

use serde_json::{json, Value};

use crate::ambiente;
use crate::armazem;
use crate::erro::Resultado;
use crate::modelo::{agora, ArgumentoScript, ExecucaoScript, ScriptDaTask, TipoArgumento};
use crate::regra;
use crate::scripts::{self, Rodador, Tipo};

/// A pasta destes scripts, dentro da pasta da task.
pub const PASTA: &str = "scripts";

/// O argumento que o app passa em "Simular". Nenhum script pode ter outro com este nome.
pub const SIMULAR: &str = "simular";

/// O nome serve em todas as linguagens (no `param()` do PowerShell, sem hífen)?
fn nome_de_argumento_valido(nome: &str) -> bool {
    nome.starts_with(|c: char| c.is_ascii_lowercase()) && nome.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// O que impede de rodar o script por causa dos argumentos que ele declara.
fn problema_nos_argumentos(argumentos: &[ArgumentoScript]) -> String {
    for (i, a) in argumentos.iter().enumerate() {
        if a.nome == SIMULAR {
            return "O argumento simular é do app: ele não pode estar na lista.".into();
        }
        if !nome_de_argumento_valido(&a.nome) {
            return format!("O argumento \"{}\" tem um nome que não serve.", a.nome);
        }
        if argumentos[..i].iter().any(|b| b.nome == a.nome) {
            return format!("O argumento {} aparece duas vezes.", a.nome);
        }
        if a.tipo == TipoArgumento::Escolha && a.opcoes.is_empty() {
            return format!("O argumento {} é de escolha, mas não traz as opções.", a.nome);
        }
    }
    String::new()
}

/// Grava os scripts da resposta do Roteirista e anota, no JSON, o que só o app
/// sabe: o arquivo, se dá para simular e o que está errado com ele.
pub fn gravar_resposta(r: &Rodador, valor: &mut Value, ao_progresso: &mut dyn FnMut(String)) -> Resultado<()> {
    let Some(lista) = valor.get_mut("scripts").and_then(Value::as_array_mut) else { return Ok(()) };
    for s in lista.iter_mut().filter(|s| s.is_object()) {
        let nome = armazem::slug(s["nome"].as_str().unwrap_or_default());
        let tipo = Tipo::de(s["tipo"].as_str().unwrap_or_default()).ok_or_else(|| regra!("O script {nome} veio em uma linguagem que o app não roda."))?;
        let conteudo = s["conteudo"].as_str().unwrap_or_default().to_string();
        if nome.is_empty() || conteudo.trim().is_empty() {
            return Err(regra!("O Roteirista mandou um script sem nome ou vazio."));
        }
        let arquivo = r.gravar(PASTA, &nome, tipo, &conteudo)?;
        ao_progresso(format!("Conferindo a sintaxe de {arquivo}"));
        let argumentos: Vec<ArgumentoScript> = serde_json::from_value(s["argumentos"].clone()).unwrap_or_default();
        let mut problema = problema_nos_argumentos(&argumentos);
        if problema.is_empty() {
            problema = tipo.erro_de_sintaxe(&r.pasta(PASTA)?.join(&arquivo));
        }
        s["nome"] = json!(nome);
        s["arquivo"] = json!(arquivo);
        s["simula"] = json!(conteudo.contains(SIMULAR));
        s["problema"] = json!(problema);
    }
    Ok(())
}

/// Confere os valores do formulário e monta a linha de argumentos. O opcional
/// vazio não vai: o script usa o padrão dele.
fn montar_argumentos(tipo: &Tipo, script: &ScriptDaTask, valores: &BTreeMap<String, String>, simular: bool) -> Resultado<Vec<String>> {
    if let Some(sobra) = valores.keys().find(|n| !script.argumentos.iter().any(|a| a.nome == **n)) {
        return Err(regra!("O script {} não tem o argumento {sobra}.", script.nome));
    }
    let mut linha = Vec::new();
    for a in &script.argumentos {
        let valor = valores.get(&a.nome).map(|v| v.trim()).unwrap_or_default();
        if valor.is_empty() {
            if a.obrigatorio {
                return Err(regra!("Preencha o argumento {}.", a.nome));
            }
            continue;
        }
        let serve = match a.tipo {
            TipoArgumento::Texto => !valor.contains('\0'),
            TipoArgumento::Numero => valor.parse::<f64>().is_ok_and(f64::is_finite),
            TipoArgumento::SimNao => matches!(valor, "true" | "false"),
            TipoArgumento::Escolha => a.opcoes.iter().any(|o| o == valor),
        };
        if !serve {
            return Err(regra!("O valor \"{valor}\" não serve para o argumento {}.", a.nome));
        }
        linha.push(tipo.argumento(&a.nome, valor));
    }
    if simular {
        linha.push(tipo.argumento(SIMULAR, "true"));
    }
    Ok(linha)
}

/// Roda o script uma vez, com os valores do formulário. Um erro aqui quer dizer
/// que ele nem começou; se começou, o que aconteceu está na `ExecucaoScript`.
pub fn rodar(r: &Rodador, script: &ScriptDaTask, valores: &BTreeMap<String, String>, simular: bool) -> Resultado<ExecucaoScript> {
    let arquivo = script.arquivo.as_str();
    let tipo = Tipo::do_arquivo(arquivo).ok_or_else(|| regra!("O app não sabe rodar {arquivo}."))?;
    let programa = tipo.programa().ok_or_else(|| regra!("Este PC não tem como rodar {arquivo}: falta {}.", tipo.programas.join(" ou ")))?;
    // Lê agora: você pode ter mexido no arquivo depois que ele foi escrito.
    let conteudo = scripts::ler(&r.pasta(PASTA)?.join(arquivo)).ok_or_else(|| regra!("O script {arquivo} não está mais na pasta da task: peça de novo."))?;
    if simular && !conteudo.contains(SIMULAR) {
        return Err(regra!("O script {arquivo} não sabe simular: rodaria de verdade."));
    }
    let faltam: Vec<&str> = script.variaveis.iter().map(String::as_str).filter(|n| !r.vars.iter().any(|v| v.nome == *n) && std::env::var_os(n).is_none()).collect();
    if !faltam.is_empty() {
        return Err(regra!("Falta no ambiente da task: {}.", faltam.join(", ")));
    }
    let argumentos = montar_argumentos(tipo, script, valores, simular)?;
    // Sem limite de tempo: uma carga pode demorar, e o "Parar" continua valendo.
    let v = r.uma_vez(PASTA, arquivo, tipo, &programa, &argumentos, None)?;
    Ok(ExecucaoScript {
        em: agora(),
        simulacao: simular,
        valores: valores.clone(),
        ok: v.ok && !(r.deve_parar)(),
        parada: (r.deve_parar)(),
        codigo_saida: v.codigo_saida,
        saida: ambiente::mascarar(&v.saida, r.vars),
        duracao_ms: v.duracao_ms,
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    fn arg(nome: &str, tipo: TipoArgumento, obrigatorio: bool) -> ArgumentoScript {
        ArgumentoScript { nome: nome.into(), tipo, obrigatorio, opcoes: if tipo == TipoArgumento::Escolha { vec!["dev".into(), "hml".into()] } else { vec![] }, ..Default::default() }
    }

    fn valores(pares: &[(&str, &str)]) -> BTreeMap<String, String> {
        pares.iter().map(|(n, v)| (n.to_string(), v.to_string())).collect()
    }

    #[test]
    fn os_valores_sao_conferidos_antes_de_rodar() {
        let s = ScriptDaTask {
            nome: "x".into(),
            argumentos: vec![arg("tela", TipoArgumento::Texto, true), arg("ordem", TipoArgumento::Numero, false), arg("ativo", TipoArgumento::SimNao, false), arg("alvo", TipoArgumento::Escolha, false)],
            ..Default::default()
        };
        let montar = |v: &[(&str, &str)], simular| montar_argumentos(Tipo::de("mjs").unwrap(), &s, &valores(v), simular);
        assert_eq!(montar(&[("tela", "a; rm -rf \"x\""), ("ordem", ""), ("ativo", "true"), ("alvo", "hml")], true).unwrap(), ["--tela=a; rm -rf \"x\"", "--ativo=true", "--alvo=hml", "--simular=true"]);
        for ruim in [&[("tela", " ")][..], &[("tela", "a"), ("ordem", "1,5")], &[("tela", "a"), ("ativo", "talvez")], &[("tela", "a"), ("alvo", "prod")], &[("tela", "a"), ("simular", "false")]] {
            assert!(montar(ruim, false).is_err(), "{ruim:?}");
        }
    }

    #[test]
    fn argumentos_que_nao_servem_travam_o_script() {
        let com = |nomes: &[&str]| problema_nos_argumentos(&nomes.iter().map(|n| arg(n, TipoArgumento::Texto, true)).collect::<Vec<_>>());
        assert_eq!(com(&["tela", "id_menu2"]), "");
        for ruim in [&["simular"][..], &["Tela"], &["id-menu"], &["2x"], &[""], &["a", "a"]] {
            assert_ne!(com(ruim), "", "{ruim:?}");
        }
        assert_ne!(problema_nos_argumentos(&[ArgumentoScript { nome: "a".into(), tipo: TipoArgumento::Escolha, ..Default::default() }]), "");
    }
}
