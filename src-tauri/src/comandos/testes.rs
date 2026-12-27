//! O contrato com as telas: todo comando que elas chamam existe, com os argumentos que ele
//! lê, e nenhum sobra. É o que nem o Rust nem o TypeScript conseguem conferir sozinhos.

use std::collections::{BTreeMap, BTreeSet};

use super::todos;

const TELAS: [&str; 2] = [include_str!("../../../src/comandos.ts"), include_str!("../../../src/api.ts")];
const WIDGETS_DO_ANDROID: [&str; 2] = [
    include_str!("../../../mobile/plugins/widgets/android/src/main/java/dev/crivo/widgets/Crivo.kt"),
    include_str!("../../../mobile/plugins/widgets/android/src/main/java/dev/crivo/widgets/Avisos.kt"),
];
const AQUI: [&str; 4] = [include_str!("task.rs"), include_str!("projeto.rs"), include_str!("integracoes.rs"), include_str!("app.rs")];

/// Estes todo comando de projeto ou de task já lê (`Pedido::projeto` e `Pedido::task_id`).
const DE_TODOS: [&str; 2] = ["pasta", "task_id"];

/// O que está entre aspas, na ordem.
fn entre_aspas(trecho: &str) -> impl Iterator<Item = &str> {
    trecho.split('"').skip(1).step_by(2)
}

/// `comando → argumentos` de cada chamada do TypeScript (uma por linha). Em `{ ...prova }`,
/// os nomes ficam no tipo dela: aqui entra só o que está escrito.
fn das_telas() -> BTreeMap<&'static str, BTreeSet<&'static str>> {
    let mut achados = BTreeMap::new();
    for linha in TELAS.iter().flat_map(|t| t.lines()) {
        let Some((_, chamada)) = linha.split_once("(\"").filter(|(antes, _)| antes.contains("chamar") || antes.contains("daTask")) else { continue };
        let (nome, resto) = chamada.split_once('"').unwrap();
        let argumentos = match resto.split_once("{ ") {
            Some((_, objeto)) => objeto.split(" }").next().unwrap().split(", ").map(|a| a.split(':').next().unwrap()).collect(),
            None => entre_aspas(resto).collect(),
        };
        achados.insert(nome, argumentos);
    }
    achados
}

/// O trecho de código de cada comando daqui.
fn do_rust() -> BTreeMap<&'static str, &'static str> {
    let inicios = ["comando(\"", "do_projeto(\"", "le_task(\"", "muda_task(\"", "demora(\""];
    let mut achados = BTreeMap::new();
    for fonte in AQUI {
        let mut cortes: Vec<usize> = inicios.iter().flat_map(|i| fonte.match_indices(i).map(|(p, _)| p)).collect();
        cortes.sort_unstable();
        cortes.push(fonte.len());
        for par in cortes.windows(2) {
            let trecho = &fonte[par[0]..par[1]];
            achados.insert(entre_aspas(trecho).next().unwrap(), trecho);
        }
    }
    achados
}

/// Os `p.arg("…")` de um trecho que não podem faltar.
fn obrigatorios(trecho: &str) -> BTreeSet<&str> {
    let pedidos = trecho.split(".arg").skip(1).filter(|p| !p.starts_with("::<Option"));
    pedidos.filter_map(|p| entre_aspas(p).next()).filter(|a| !DE_TODOS.contains(a)).collect()
}

#[test]
fn as_telas_e_o_rust_tem_os_mesmos_comandos() {
    let nomes: Vec<&str> = todos().map(|c| c.nome).collect();
    let daqui: BTreeSet<&str> = nomes.iter().copied().collect();
    assert_eq!(nomes.len(), daqui.len(), "há um comando repetido");

    let telas = das_telas();
    let faltam: Vec<_> = telas.keys().filter(|n| !daqui.contains(*n)).collect();
    assert!(faltam.is_empty(), "a tela chama, e o Rust não tem: {faltam:?}");

    let no_widget = |nome: &str| WIDGETS_DO_ANDROID.iter().any(|w| w.contains(&format!("\"{nome}\"")));
    let sobram: Vec<_> = daqui.iter().filter(|n| !telas.contains_key(*n) && !no_widget(n)).collect();
    assert!(sobram.is_empty(), "ninguém chama: {sobram:?}");
}

#[test]
fn as_telas_mandam_os_argumentos_que_o_rust_le() {
    let rust = do_rust();
    for (nome, argumentos) in das_telas() {
        let trecho = rust[nome];
        let le = |a: &str| DE_TODOS.contains(&a) || trecho.contains(&format!("\"{a}\"")) || trecho.contains(&format!("{a}(p)"));
        for a in argumentos.iter().filter(|a| !a.starts_with("...")) {
            assert!(le(a), "a tela manda \"{a}\" em \"{nome}\", e o Rust não lê");
        }
        if !argumentos.iter().any(|a| a.starts_with("...")) {
            let faltam: Vec<_> = obrigatorios(trecho).into_iter().filter(|a| !argumentos.contains(a)).collect();
            assert!(faltam.is_empty(), "\"{nome}\" precisa de {faltam:?}, e a tela não manda");
        }
    }
}
