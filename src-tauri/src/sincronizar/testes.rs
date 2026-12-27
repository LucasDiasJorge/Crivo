use super::*;

/// Um "servidor", o clone do colega e o seu clone, numa pasta temporária.
struct Cenario(PathBuf);

impl Cenario {
    fn novo(nome: &str) -> Self {
        let raiz = std::env::temp_dir().join(format!("tfl-sinc-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(&raiz).unwrap();
        let c = Cenario(raiz);
        c.git("", &["init", "-q", "--bare", "-b", "main", "servidor"]);
        c.git("", &["clone", "-q", "servidor", "colega"]);
        c.git("colega", &["checkout", "-q", "-b", "main"]);
        c.commit("colega", "a.txt", "1\n");
        c.git("colega", &["push", "-q", "-u", "origin", "main"]);
        c.git("", &["clone", "-q", "servidor", "meu"]);
        c.git("meu", &["config", "user.name", "Eu"]);
        c.git("meu", &["config", "user.email", "eu@exemplo.com"]);
        c
    }
    fn git(&self, dir: &str, args: &[&str]) -> String {
        let s = Command::new("git").args(["-c", "user.name=T", "-c", "user.email=t@exemplo.com"]).args(args).current_dir(self.0.join(dir)).output().expect("git instalado");
        assert!(s.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&s.stderr));
        String::from_utf8_lossy(&s.stdout).trim().to_string()
    }
    fn commit(&self, dir: &str, arquivo: &str, texto: &str) {
        std::fs::write(self.0.join(dir).join(arquivo), texto).unwrap();
        self.git(dir, &["add", arquivo]);
        self.git(dir, &["commit", "-q", "-m", arquivo]);
    }
    /// O colega publica uma mudança na principal.
    fn publicar(&self, arquivo: &str, texto: &str) {
        self.commit("colega", arquivo, texto);
        self.git("colega", &["push", "-q"]);
    }
    fn ler(&self, arquivo: &str) -> String {
        std::fs::read_to_string(self.0.join("meu").join(arquivo)).unwrap_or_default().replace("\r\n", "\n")
    }
    fn escrever(&self, arquivo: &str, texto: &str) {
        std::fs::write(self.0.join("meu").join(arquivo), texto).unwrap();
    }
    fn atualizar(&self) -> ProjetoAtualizado {
        let pasta = self.0.join("meu");
        let mut r = ProjetoAtualizado { nome: String::new(), pasta: String::new(), branch: String::new(), principal: String::new(), situacao: Situacao::Pendente, commits: 0, detalhe: String::new(), arquivos: vec![] };
        match um(&pasta, &mut r, &Mudo) {
            Ok(s) => r.situacao = s,
            Err((s, d)) => (r.situacao, r.detalhe) = (s, d),
        }
        r
    }
}

impl Drop for Cenario {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn na_principal_avanca_e_respeita_o_que_nao_foi_commitado() {
    let c = Cenario::novo("avanca");
    assert_eq!(c.atualizar().situacao, Situacao::EmDia);

    c.publicar("b.txt", "novo\n");
    c.escrever("a.txt", "mexido por mim\n"); // não atrapalha: a principal mudou outro arquivo
    let r = c.atualizar();
    assert_eq!((r.situacao, r.commits, r.principal.as_str(), r.branch.as_str()), (Situacao::Atualizado, 1, "origin/main", "main"), "{r:?}");
    assert_eq!((c.ler("b.txt"), c.ler("a.txt")), ("novo\n".into(), "mexido por mim\n".into()));

    c.publicar("a.txt", "2\n"); // agora atrapalha: não mexe em nada
    let r = c.atualizar();
    assert_eq!(r.situacao, Situacao::Pendente, "{r:?}");
    assert_eq!(c.ler("a.txt"), "mexido por mim\n");
}

#[test]
fn na_branch_da_task_junta_e_o_diff_continua_so_dela() {
    let c = Cenario::novo("junta");
    c.git("meu", &["checkout", "-q", "-b", "task"]);
    c.commit("meu", "meu.txt", "minha parte\n");
    c.publicar("b.txt", "do colega\n");

    c.escrever("meu.txt", "ainda sem commit\n");
    assert_eq!(c.atualizar().situacao, Situacao::Pendente);
    assert_eq!(c.ler("meu.txt"), "ainda sem commit\n");
    c.git("meu", &["checkout", "-q", "--", "meu.txt"]);

    let r = c.atualizar();
    assert_eq!((r.situacao, r.commits, r.branch.as_str()), (Situacao::Atualizado, 1, "task"), "{r:?}");
    assert_eq!((c.ler("b.txt"), c.ler("meu.txt")), ("do colega\n".into(), "minha parte\n".into()));
    // A `main` daqui ficou para trás, mas o Revisor não recebe o código do colega.
    assert_eq!(git::arquivos_alterados(&c.0.join("meu"), "main"), ["meu.txt"]);
    // Nada foi enviado.
    assert_eq!(c.git("servidor", &["branch", "--format=%(refname:short)"]), "main");
    assert_eq!(c.atualizar().situacao, Situacao::EmDia);
}

#[test]
fn conflito_desfaz_tudo() {
    let c = Cenario::novo("conflito");
    c.git("meu", &["checkout", "-q", "-b", "task"]);
    c.commit("meu", "a.txt", "meu\n");
    c.publicar("a.txt", "do colega\n");
    let antes = c.git("meu", &["rev-parse", "HEAD"]);

    let r = c.atualizar();
    assert_eq!((r.situacao, r.arquivos), (Situacao::Conflito, vec!["a.txt".to_string()]));
    assert_eq!(c.ler("a.txt"), "meu\n");
    assert_eq!(c.git("meu", &["rev-parse", "HEAD"]), antes);
    assert_eq!(c.git("meu", &["status", "--porcelain"]), "");

    // Um merge que VOCÊ começou não é tocado.
    let _ = Command::new("git").args(["merge", "-q", "origin/main"]).current_dir(c.0.join("meu")).output();
    assert_eq!(c.atualizar().situacao, Situacao::Pendente);
    assert!(git::existe(&c.0.join("meu"), "MERGE_HEAD"));
}

#[test]
fn diz_por_que_nao_deu() {
    let c = Cenario::novo("motivos");
    c.git("meu", &["checkout", "-q", "--detach"]);
    assert!(c.atualizar().detalhe.contains("HEAD solto"));
    c.git("meu", &["checkout", "-q", "main"]);
    c.git("meu", &["remote", "set-url", "origin", "../nao-existe"]);
    assert_eq!(c.atualizar().situacao, Situacao::Falhou);
    c.git("meu", &["remote", "remove", "origin"]);
    assert!(c.atualizar().detalhe.contains("remoto"));
    assert!(escrever(&c.0, &["push"], &Mudo).is_err());
}

#[test]
fn a_principal_e_a_dos_ajustes_ou_a_do_remoto() {
    let c = Cenario::novo("principal");
    let meu = c.0.join("meu");
    c.git("colega", &["push", "-q", "origin", "main:develop"]);
    c.git("meu", &["fetch", "-q"]);
    assert_eq!(principal(&meu, "origin").as_deref(), Some("origin/main"));
    let mut config = armazem::ler_config(&meu);
    config.branch_base = "develop".into();
    armazem::gravar_config(&meu, &config).unwrap();
    assert_eq!(principal(&meu, "origin").as_deref(), Some("origin/develop"));
    config.branch_base = "nao-existe".into();
    armazem::gravar_config(&meu, &config).unwrap();
    assert_eq!(principal(&meu, "origin").as_deref(), Some("origin/main"));
}

#[test]
fn workspace_atualiza_todos_e_um_problema_nao_para_os_outros() {
    let c = Cenario::novo("workspace");
    c.publicar("b.txt", "novo\n");
    let solta = c.0.join("solta");
    std::fs::create_dir_all(&solta).unwrap();
    let p = |dir: &Path| crate::modelo::ProjetoDaTask { pasta: dir.display().to_string(), papel: String::new() };
    let w = workspace::criar("sincronizar", &[p(&solta), p(&c.0.join("meu"))]).unwrap();
    let r = atualizar(&w, &[], &Mudo).unwrap();
    assert_eq!(r.iter().map(|x| (x.nome.as_str(), x.situacao)).collect::<Vec<_>>(), [("solta", Situacao::Pendente), ("meu", Situacao::Atualizado)]);
    assert!(atualizar(&w, &[], &crate::andamento::Gravador::parado()).is_err());
    std::fs::remove_dir_all(&w).unwrap();
}

#[test]
fn a_cor_de_cada_situacao() {
    let c = Cenario::novo("cores");
    let ver = |buscar| situacao(&c.0.join("meu"), buscar).remove(0);
    assert_eq!(ver(true).cor, Cor::Verde);

    c.publicar("b.txt", "novo\n");
    assert_eq!(ver(false).cor, Cor::Verde); // sem buscar, ainda não sabe
    let antes = c.git("meu", &["rev-parse", "HEAD"]);
    let s = ver(true);
    assert_eq!((s.cor, s.atras, s.principal.as_str(), s.branch.as_str()), (Cor::Amarelo, 1, "origin/main", "main"));
    assert_eq!((c.git("meu", &["rev-parse", "HEAD"]), c.ler("b.txt")), (antes, String::new()), "conferir não mexe em nada");

    // Commits dos dois lados e mudanças sem commit: não dá para juntar por aqui.
    c.commit("meu", "meu.txt", "1\n");
    assert_eq!(ver(false).cor, Cor::Amarelo);
    c.escrever("meu.txt", "2\n");
    assert_eq!(ver(false).cor, Cor::Vermelho);

    c.git("meu", &["remote", "set-url", "origin", "../nao-existe"]);
    let s = ver(true);
    assert!(s.cor == Cor::Vermelho && s.detalhe.contains("fetch"), "{s:?}");
    c.git("meu", &["remote", "remove", "origin"]);
    assert_eq!(ver(true).cor, Cor::Cinza);
}

#[test]
fn acha_e_atualiza_os_repositorios_de_dentro_da_pasta() {
    let c = Cenario::novo("dentro");
    // Uma pasta com Git próprio e três clones dentro, um deles mais fundo.
    c.git("", &["init", "-q", "-b", "main", "tudo"]);
    c.commit("tudo", "leia.txt", "1\n");
    for destino in ["tudo/api", "tudo/grupo/app", "tudo/node_modules/dep"] {
        c.git("", &["clone", "-q", "servidor", destino]);
    }
    // Um submódulo: o `.git` é um arquivo que aponta para o repositório de fora.
    std::fs::create_dir_all(c.0.join("tudo/sub")).unwrap();
    std::fs::write(c.0.join("tudo/sub/.git"), "gitdir: ../.git/modules/sub\n").unwrap();
    c.publicar("b.txt", "novo\n");

    let tudo = c.0.join("tudo");
    let s = situacao(&tudo, true);
    assert_eq!(
        s.iter().map(|x| (x.dentro.as_str(), x.cor, x.atras)).collect::<Vec<_>>(),
        [("", Cor::Cinza, 0), ("api", Cor::Amarelo, 1), ("grupo/app", Cor::Amarelo, 1)]
    );

    // Só o pedido, e só o que está na pasta aberta.
    let r = atualizar(&tudo, &[s[1].pasta.clone()], &Mudo).unwrap();
    assert_eq!(r.iter().map(|x| (x.nome.as_str(), x.situacao)).collect::<Vec<_>>(), [("api", Situacao::Atualizado)]);
    assert_eq!(situacao(&tudo, false).iter().map(|x| x.cor).collect::<Vec<_>>(), [Cor::Cinza, Cor::Verde, Cor::Amarelo]);
    assert!(atualizar(&tudo, &[c.0.join("meu").display().to_string()], &Mudo).is_err());
}
