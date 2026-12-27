use std::process::Command;

use super::*;

/// Um repositório com um commit e uma task, numa pasta temporária.
struct Cenario(PathBuf);

impl Cenario {
    fn novo(nome: &str) -> Self {
        let raiz = std::env::temp_dir().join(format!("tfl-voltar-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let c = Cenario(raiz);
        c.iniciar("p");
        c.escrever("p/.gitignore", "node_modules/\n.env\n");
        c.escrever("p/a.txt", "a\n");
        c.escrever("p/b.txt", "b\n");
        c.git("p", &["add", "."]);
        c.git("p", &["commit", "-q", "-m", "1"]);
        crate::projeto::preparar(&c.p(), false).unwrap();
        c
    }
    fn p(&self) -> PathBuf {
        self.0.join("p")
    }
    fn iniciar(&self, dir: &str) {
        std::fs::create_dir_all(self.0.join(dir)).unwrap();
        self.git(dir, &["init", "-q", "-b", "main"]);
    }
    fn git(&self, dir: &str, args: &[&str]) -> String {
        let s = Command::new("git").args(["-c", "user.name=T", "-c", "user.email=t@exemplo.com"]).args(args).current_dir(self.0.join(dir)).output().expect("git instalado");
        assert!(s.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&s.stderr));
        String::from_utf8_lossy(&s.stdout).trim().to_string()
    }
    fn escrever(&self, arquivo: &str, texto: &str) {
        let caminho = self.0.join(arquivo);
        std::fs::create_dir_all(caminho.parent().unwrap()).unwrap();
        std::fs::write(caminho, texto).unwrap();
    }
    fn ler(&self, arquivo: &str) -> Option<String> {
        std::fs::read_to_string(self.0.join(arquivo)).ok().map(|t| t.replace("\r\n", "\n"))
    }
    fn apagar(&self, arquivo: &str) {
        std::fs::remove_file(self.0.join(arquivo)).unwrap();
    }
    /// "Roda o Desenvolvedor": o que `mexer` faz entre os dois retratos.
    fn executar(&self, mexer: impl FnOnce()) {
        let retrato = antes(&self.p(), "001-t", &[self.p()]).unwrap().unwrap();
        mexer();
        // Como em `fluxo::executar`: a primeira é a que acha a pasta sem nada.
        let primeira = super::ler(&self.p(), "001-t").is_none();
        retrato.guardar(&self.p(), "001-t", "implementar", None, Some(RelatoImplementacao::default()), primeira).unwrap();
    }
    fn ao_inicio(&self) -> Resultado<usize> {
        voltar_ao_inicio(&self.p(), "001-t", &[self.p()], Some(RelatoImplementacao::default()))
    }
    fn trocar(&self, refazer: bool) -> Resultado<Ponto> {
        trocar(&self.p(), "001-t", refazer)
    }
    fn resumo(&self) -> Option<Resumo> {
        super::ler(&self.p(), "001-t").map(|p| p.resumo())
    }
}
impl Drop for Cenario {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn desfaz_e_refaz_tudo_o_que_a_execucao_mudou_e_so_isso() {
    let c = Cenario::novo("ida-e-volta");
    // O seu trabalho sem commit, preparado e solto: volta exatamente a isto.
    c.escrever("p/a.txt", "a\nmeu, preparado\n");
    c.git("p", &["add", "a.txt"]);
    c.escrever("p/a.txt", "a\nmeu, preparado\nmeu, solto\n");
    c.escrever("p/meu-novo.txt", "meu\n");
    let (indice, objetos) = (c.git("p", &["ls-files", "-s"]), c.git("p", &["count-objects"]));

    c.executar(|| {
        c.escrever("p/a.txt", "do agente\n");
        c.escrever("p/meu-novo.txt", "do agente\n");
        c.apagar("p/b.txt");
        c.escrever("p/src/nova/x.ts", "x\n");
        c.escrever("p/node_modules/z.js", "ignorado\n");
    });
    let r = c.resumo().unwrap();
    assert_eq!((r.total, r.desfeito, r.acao.as_str()), (4, false, "implementar"));
    assert_eq!(r.arquivos, ["a.txt", "b.txt", "meu-novo.txt", "src/nova/x.ts"]);
    // Você mexe em outro arquivo: não atrapalha, e fica.
    c.escrever("p/outro.txt", "depois\n");

    assert!(c.trocar(false).unwrap().desfeito);
    assert_eq!(c.ler("p/a.txt").unwrap(), "a\nmeu, preparado\nmeu, solto\n");
    assert_eq!((c.ler("p/b.txt").unwrap(), c.ler("p/meu-novo.txt").unwrap()), ("b\n".into(), "meu\n".into()));
    assert!(!c.p().join("src").exists(), "as pastas que ficaram vazias saem");
    assert_eq!((c.ler("p/outro.txt").unwrap(), c.ler("p/node_modules/z.js").unwrap()), ("depois\n".into(), "ignorado\n".into()));
    assert!(c.trocar(false).is_err(), "já foi desfeita");

    assert!(!c.trocar(true).unwrap().desfeito);
    assert_eq!((c.ler("p/a.txt").unwrap(), c.ler("p/b.txt"), c.ler("p/src/nova/x.ts").unwrap()), ("do agente\n".into(), None, "x\n".into()));
    // O seu Git não viu nada: o índice é o mesmo e nenhum objeto entrou.
    assert_eq!((c.git("p", &["ls-files", "-s"]), c.git("p", &["count-objects"])), (indice, objetos));
}

#[test]
fn se_voce_editou_depois_nada_muda() {
    let c = Cenario::novo("editado");
    c.executar(|| {
        c.escrever("p/a.txt", "do agente\n");
        c.escrever("p/b.txt", "do agente\n");
    });
    c.escrever("p/b.txt", "do agente, e meu\n");
    let erro = c.trocar(false).unwrap_err().to_string();
    assert!(erro.contains("b.txt") && !erro.contains("a.txt"), "{erro}");
    assert_eq!((c.ler("p/a.txt").unwrap(), c.ler("p/b.txt").unwrap()), ("do agente\n".into(), "do agente, e meu\n".into()));

    // Em outra branch também não.
    c.escrever("p/b.txt", "do agente\n");
    c.git("p", &["checkout", "-q", "-b", "outra"]);
    assert!(c.trocar(false).unwrap_err().to_string().contains("outra"));
    c.git("p", &["checkout", "-q", "main"]);
    c.trocar(false).unwrap();
    assert_eq!(c.ler("p/a.txt").unwrap(), "a\n");
}

#[test]
fn o_que_era_ignorado_nunca_e_apagado() {
    let c = Cenario::novo("ignorado");
    c.escrever("p/.env", "SENHA=1\n");
    c.escrever("p/so-ignorados/node_modules/m.js", "m\n");
    c.executar(|| {
        // Sem a regra, o .env passa a aparecer como arquivo novo.
        c.escrever("p/.gitignore", "*.log\n");
        c.escrever("p/so-ignorados/novo.ts", "n\n");
    });
    assert_eq!(c.resumo().unwrap().arquivos, [".gitignore", "so-ignorados/novo.ts"]);
    c.trocar(false).unwrap();
    assert_eq!(c.ler("p/.env").unwrap(), "SENHA=1\n");
    assert_eq!(c.ler("p/so-ignorados/node_modules/m.js").unwrap(), "m\n");
    assert!(c.ler("p/so-ignorados/novo.ts").is_none());
}

#[test]
fn cada_repositorio_volta_no_seu_e_o_ponto_velho_sai() {
    let c = Cenario::novo("varios");
    c.iniciar("p/servico"); // um repositório dentro do outro, ainda sem commit
    c.escrever("p/servico/s.txt", "s\n");
    c.executar(|| c.escrever("p/a.txt", "primeira\n"));
    c.executar(|| {
        c.escrever("p/a.txt", "segunda\n");
        c.escrever("p/servico/s.txt", "segunda\n");
    });
    assert_eq!(c.resumo().unwrap().arquivos, ["p/a.txt", "servico/s.txt"]);
    let voltar = pasta(&c.p(), "001-t").unwrap();
    let quantos = || std::fs::read_dir(&voltar).unwrap().count();
    assert_eq!(quantos(), 4, "o ponto.json, o inicio.json, a pasta da última e a do início");
    // Uma execução que não muda nada deixa o ponto como estava.
    c.executar(|| {});
    assert_eq!((c.resumo().unwrap().total, quantos()), (2, 4));

    c.trocar(false).unwrap();
    assert_eq!((c.ler("p/a.txt").unwrap(), c.ler("p/servico/s.txt").unwrap()), ("primeira\n".into(), "s\n".into()));
    esquecer(&c.p(), "001-t");
    assert!(c.resumo().is_none() && c.trocar(true).is_err());
}

#[test]
fn arquivo_que_virou_pasta_e_atalho_voltam() {
    let c = Cenario::novo("tipos");
    c.executar(|| {
        c.apagar("p/a.txt");
        c.escrever("p/a.txt/dentro.txt", "d\n");
    });
    c.trocar(false).unwrap();
    assert_eq!(c.ler("p/a.txt").unwrap(), "a\n");
    c.trocar(true).unwrap();
    assert_eq!(c.ler("p/a.txt/dentro.txt").unwrap(), "d\n");
}

#[test]
fn se_parar_no_meio_volta_ao_que_estava() {
    let c = Cenario::novo("meio");
    c.escrever("p/pasta/x.txt", "x\n");
    c.executar(|| {
        c.escrever("p/novo.txt", "n\n");
        c.apagar("p/a.txt");
        c.escrever("p/a.txt/dentro.txt", "d\n");
        c.apagar("p/pasta/x.txt");
    });
    // Um arquivo ignorado dentro da pasta que tomou o lugar de a.txt.
    c.escrever("p/a.txt/.env", "SENHA=1\n");
    assert!(c.trocar(false).unwrap_err().to_string().contains("a.txt"));
    assert_eq!((c.ler("p/novo.txt").unwrap(), c.ler("p/a.txt/dentro.txt").unwrap(), c.ler("p/a.txt/.env").unwrap()), ("n\n".into(), "d\n".into(), "SENHA=1\n".into()));
    c.apagar("p/a.txt/.env");

    // E um arquivo seu no lugar da pasta que voltaria.
    std::fs::remove_dir(c.p().join("pasta")).unwrap();
    c.escrever("p/pasta", "meu\n");
    assert!(c.trocar(false).is_err());
    assert_eq!(c.ler("p/pasta").unwrap(), "meu\n");
    c.apagar("p/pasta");
    c.trocar(false).unwrap();
    assert_eq!((c.ler("p/a.txt").unwrap(), c.ler("p/pasta/x.txt").unwrap(), c.ler("p/novo.txt")), ("a\n".into(), "x\n".into(), None));
}

#[test]
fn volta_a_antes_de_o_desenvolvedor_tocar_em_cada_arquivo() {
    let c = Cenario::novo("inicio");
    c.escrever("p/meu.txt", "meu\n");
    c.executar(|| {
        c.escrever("p/a.txt", "primeira\n");
        c.escrever("p/criado.txt", "n\n");
        c.apagar("p/b.txt");
    });
    // Entre uma execução e outra, um arquivo seu, que a segunda também muda.
    c.escrever("p/entre.txt", "seu\n");
    c.executar(|| {
        c.escrever("p/a.txt", "segunda\n");
        c.escrever("p/entre.txt", "do agente\n");
    });
    assert_eq!(inicio(&c.p(), "001-t").unwrap().total, 4);
    assert_eq!(mudados_pelo_agente(&c.p(), "001-t").len(), 4);
    // Depois dela, você mexe num arquivo dele e em outro que não é.
    c.escrever("p/a.txt", "segunda, e minha\n");
    c.escrever("p/meu.txt", "meu, depois\n");

    assert_eq!(c.ao_inicio().unwrap(), 4);
    assert_eq!((c.ler("p/a.txt").unwrap(), c.ler("p/b.txt").unwrap(), c.ler("p/criado.txt"), c.ler("p/entre.txt").unwrap()), ("a\n".into(), "b\n".into(), None, "seu\n".into()));
    assert_eq!(c.ler("p/meu.txt").unwrap(), "meu, depois\n", "o que não é dele fica");
    assert!(inicio(&c.p(), "001-t").is_none() && c.ao_inicio().is_err());

    // Desfazer traz tudo, com a sua edição, e o início volta a valer.
    desfazer_volta_ao_inicio(&c.p(), "001-t", true).unwrap();
    assert_eq!((c.ler("p/a.txt").unwrap(), c.ler("p/b.txt"), c.ler("p/entre.txt").unwrap()), ("segunda, e minha\n".into(), None, "do agente\n".into()));
    assert!(c.resumo().is_none());
    assert_eq!(c.ao_inicio().unwrap(), 4);
    // Dali, uma implementação nova tem o seu próprio início, e os retratos velhos saem.
    let retrato = antes(&c.p(), "001-t", &[c.p()]).unwrap().unwrap();
    c.escrever("p/a.txt", "de novo\n");
    retrato.guardar(&c.p(), "001-t", "implementar", None, None, true).unwrap();
    assert_eq!(inicio(&c.p(), "001-t").unwrap().arquivos, ["a.txt"]);
    let pastas = std::fs::read_dir(pasta(&c.p(), "001-t").unwrap()).unwrap().flatten().filter(|e| e.path().is_dir()).count();
    assert_eq!(pastas, 1);
}

#[test]
fn se_nao_der_para_voltar_ao_inicio_nada_muda() {
    let c = Cenario::novo("inicio-meio");
    c.executar(|| c.escrever("p/b.txt", "do agente\n"));
    c.executar(|| {
        c.apagar("p/a.txt");
        c.escrever("p/novo.txt", "n\n");
    });
    // Uma pasta sua no lugar de um arquivo que voltaria.
    c.escrever("p/a.txt/.env", "SENHA=1\n");
    assert!(c.ao_inicio().unwrap_err().to_string().contains("a.txt"));
    assert_eq!((c.ler("p/b.txt").unwrap(), c.ler("p/novo.txt").unwrap(), c.ler("p/a.txt/.env").unwrap()), ("do agente\n".into(), "n\n".into(), "SENHA=1\n".into()));
    c.apagar("p/a.txt/.env");
    std::fs::remove_dir(c.p().join("a.txt")).unwrap();
    // Em outra branch também não.
    c.git("p", &["checkout", "-q", "-b", "outra"]);
    assert!(c.ao_inicio().unwrap_err().to_string().contains("outra"));
    c.git("p", &["checkout", "-q", "main"]);
    assert_eq!(c.ao_inicio().unwrap(), 3);
}

#[test]
fn sem_git_nao_ha_ponto() {
    let c = Cenario::novo("sem-git");
    let solta = c.0.join("solta");
    std::fs::create_dir_all(&solta).unwrap();
    assert!(antes(&c.p(), "001-t", &[solta]).unwrap().is_none());
}
