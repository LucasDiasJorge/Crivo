use super::*;
use crate::modelo::ProjetoDaTask;

fn pasta_temp(nome: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("tfl-multi-{nome}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn um_projeto_so_nao_muda_o_prompt() {
    let a = pasta_temp("um");
    let m = membros(&a, &Task::default());
    assert_eq!(m.len(), 1);
    assert!(bloco_para_prompt(&m).is_empty());
    std::fs::remove_dir_all(&a).unwrap();
}

#[test]
fn bloco_lista_projetos_papeis_e_decisoes() {
    let (a, b) = (pasta_temp("principal"), pasta_temp("api"));
    std::fs::write(b.join("Cargo.toml"), "[package]").unwrap();
    crate::projeto::preparar(&b, false).unwrap();
    crate::memoria::gravar(
        &b,
        "001-x",
        "2026-12-20",
        &[crate::modelo::ItemMemoria { tipo: crate::modelo::TipoMemoria::Decisao, titulo: "Erros em RFC 7807".into(), texto: "x".into(), motivo: String::new(), destino: String::new() }],
    )
    .unwrap();
    let task = Task { projetos: vec![ProjetoDaTask { pasta: b.display().to_string(), papel: "API do backend".into() }], ..Default::default() };
    let m = membros(&a, &task);
    assert_eq!(m.len(), 2);
    let t = bloco_para_prompt(&m);
    assert!(t.contains("API do backend"));
    assert!(t.contains("teste: `cargo test`"), "comando de teste do outro projeto");
    assert!(t.contains("Erros em RFC 7807"), "decisões do outro projeto entram");
    assert_eq!(pastas_extras(&m), vec![b.clone()]);
    std::fs::remove_dir_all(&a).unwrap();
    std::fs::remove_dir_all(&b).unwrap();
}

#[test]
fn projeto_que_sumiu_do_disco_fica_de_fora() {
    let a = pasta_temp("sumiu");
    let task = Task { projetos: vec![ProjetoDaTask { pasta: "Z:/nao/existe".into(), papel: String::new() }], ..Default::default() };
    assert_eq!(membros(&a, &task).len(), 1);
    std::fs::remove_dir_all(&a).unwrap();
}
