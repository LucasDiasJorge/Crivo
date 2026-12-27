//! O que todo script que o app roda tem em comum, seja teste do QA (`scripts_qa.rs`)
//! ou script pedido por você no fim da task (`scripts_da_task.rs`): as linguagens
//! que este PC roda, o ambiente sempre igual, onde o arquivo fica e a execução.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde_json::json;

use crate::ambiente::Variavel;
use crate::armazem;
use crate::copilot::no_path;
use crate::erro::Resultado;
use crate::modelo::Verificacao;
use crate::multiprojeto::Membro;
use crate::regra;
use crate::verificacao;

/// O ambiente igual em toda execução: sem ele, o fuso do PC ou a ordem de um
/// `dict` do Python mudariam o resultado. As variáveis da task valem por cima.
pub const AMBIENTE_FIXO: &[(&str, &str)] = &[("TZ", "UTC"), ("CI", "1"), ("NO_COLOR", "1"), ("PYTHONHASHSEED", "0"), ("PYTHONIOENCODING", "utf-8"), ("PYTHONDONTWRITEBYTECODE", "1")];

/// Com esta variável, o comando que confere a sintaxe sabe qual é o arquivo.
const ARQUIVO_A_CONFERIR: &str = "CRIVO_SCRIPT";

/// Uma linguagem de script: a extensão, quem a roda e os argumentos antes do arquivo.
/// Mudou aqui? Mude o `enum` de `schemas/qa.json` e de `schemas/scripts.json`.
pub struct Tipo {
    pub extensao: &'static str,
    pub programas: &'static [&'static str],
    pub argumentos: &'static [&'static str],
    /// Como se escreve um argumento: o que vem antes do nome e entre ele e o valor.
    argumento: (&'static str, &'static str),
    /// Confere só a sintaxe, sem rodar (o arquivo vem em `$CRIVO_SCRIPT` e no fim).
    conferir: &'static [&'static str],
}

const PADRAO: (&str, &str) = ("--", "=");

pub const TIPOS: &[Tipo] = &[
    Tipo { extensao: "mjs", programas: &["node"], argumentos: &[], argumento: PADRAO, conferir: &["--check"] },
    // No Windows, `python` pode ser só o atalho que abre a loja: o `py` vem antes.
    Tipo {
        extensao: "py",
        programas: if cfg!(windows) { &["py", "python"] } else { &["python3", "python"] },
        argumentos: &[],
        argumento: PADRAO,
        conferir: &["-c", "import ast,os;ast.parse(open(os.environ['CRIVO_SCRIPT'],encoding='utf-8').read())"],
    },
    // No Windows, o `bash` do PATH costuma ser o do WSL, que enxerga outro disco.
    Tipo { extensao: "sh", programas: if cfg!(windows) { &[] } else { &["bash"] }, argumentos: &[], argumento: PADRAO, conferir: &["-n"] },
    Tipo {
        extensao: "ps1",
        programas: &["pwsh", "powershell"],
        argumentos: &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"],
        // `-nome:valor`: é o que o PowerShell liga ao `param()`, mesmo com `-` ou `:` no valor.
        argumento: ("-", ":"),
        conferir: &["-NoProfile", "-NonInteractive", "-Command", "$e=$null;[void][System.Management.Automation.Language.Parser]::ParseFile($env:CRIVO_SCRIPT,[ref]$null,[ref]$e);if($e){$e|ForEach-Object{\"linha $($_.Extent.StartLineNumber): $($_.Message)\"};exit 1};exit 0"],
    },
    Tipo { extensao: "php", programas: &["php"], argumentos: &[], argumento: PADRAO, conferir: &["-l"] },
    Tipo { extensao: "rb", programas: &["ruby"], argumentos: &[], argumento: PADRAO, conferir: &["-c"] },
];

/// Um teste do Playwright. Só do QA, e só quando o projeto tem o `@playwright/test`
/// (veja `Playwright`): por isso fica fora de `TIPOS`.
pub static PLAYWRIGHT: Tipo = Tipo { extensao: "spec.ts", programas: &["node"], argumentos: &[], argumento: PADRAO, conferir: &[] };

/// Como o QA chama este tipo na resposta.
pub const NOME_PLAYWRIGHT: &str = "playwright";

impl Tipo {
    pub fn de(extensao: &str) -> Option<&'static Tipo> {
        TIPOS.iter().find(|t| t.extensao == extensao)
    }

    /// O tipo que o QA escolheu: uma linguagem ou o Playwright.
    pub fn do_qa(nome: &str) -> Option<&'static Tipo> {
        if nome == NOME_PLAYWRIGHT { Some(&PLAYWRIGHT) } else { Tipo::de(nome) }
    }

    pub fn eh_playwright(&self) -> bool {
        self.extensao == PLAYWRIGHT.extensao
    }

    /// A linguagem de um arquivo (`ca-01.mjs`), pela extensão.
    pub fn do_arquivo(arquivo: &str) -> Option<&'static Tipo> {
        if arquivo.ends_with(&format!(".{}", PLAYWRIGHT.extensao)) {
            return Some(&PLAYWRIGHT);
        }
        arquivo.rsplit_once('.').and_then(|(_, e)| Tipo::de(e))
    }

    /// O programa que roda este tipo, se este PC tiver.
    pub fn programa(&self) -> Option<PathBuf> {
        self.programas.iter().find_map(|p| no_path(p))
    }

    /// `--tela=clientes` (ou `-tela:clientes`, no PowerShell).
    pub fn argumento(&self, nome: &str, valor: &str) -> String {
        let (antes, entre) = self.argumento;
        format!("{antes}{nome}{entre}{valor}")
    }

    /// O erro de sintaxe do arquivo, sem rodar nada. Vazio = está certo (ou não
    /// deu para conferir: quem roda depois descobre).
    pub fn erro_de_sintaxe(&self, caminho: &Path) -> String {
        let Some(programa) = self.programa() else { return String::new() };
        let mut cmd = Command::new(programa);
        cmd.args(self.conferir).envs(AMBIENTE_FIXO.iter().copied()).env(ARQUIVO_A_CONFERIR, caminho);
        if !self.conferir.contains(&"-Command") {
            cmd.arg(caminho);
        }
        match verificacao::rodar_processo(cmd, "sintaxe", Some(Duration::from_secs(30)), |_| {}) {
            Ok(v) if v.codigo_saida.is_some_and(|c| c != 0) => verificacao::final_do_texto(&v.saida, 400),
            _ => String::new(),
        }
    }
}

/// O caminho de um script, relativo à pasta em que os agentes rodam.
/// `subpasta`: `testes` (do QA) ou `scripts` (os que você pediu).
pub fn caminho_relativo(task_id: &str, subpasta: &str, arquivo: &str) -> String {
    format!(".memoria/tasks/{task_id}/{subpasta}/{arquivo}")
}

/// O comando de um script (`node .memoria/tasks/…/ca-01.mjs`).
pub fn comando(task_id: &str, subpasta: &str, arquivo: &str) -> String {
    let tipo = Tipo::do_arquivo(arquivo);
    if tipo.is_some_and(Tipo::eh_playwright) {
        let config = caminho_relativo(task_id, subpasta, Playwright::CONFIG);
        return format!("npx playwright test --config {config} {arquivo}");
    }
    let programa = tipo.and_then(|t| t.programa()).and_then(|p| p.file_stem().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default();
    let argumentos = tipo.map(|t| t.argumentos.join(" ")).unwrap_or_default();
    [programa, argumentos, caminho_relativo(task_id, subpasta, arquivo)].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ")
}

/// O comando para você rodar um script na mão, a partir de `codigo` (a pasta em que o app
/// o roda). Com uma cópia do código, a `.memoria` está em outro lugar: vai o caminho inteiro.
pub fn comando_em(projeto: &Path, codigo: &Path, task_id: &str, subpasta: &str, arquivo: &str) -> String {
    let comando = comando(task_id, subpasta, arquivo);
    if projeto == codigo {
        return comando;
    }
    let casa = projeto.display().to_string().replace('\\', "/");
    comando
        .split(' ')
        .map(|p| match p.strip_prefix(".memoria/") {
            Some(resto) => format!("\"{casa}/.memoria/{resto}\""),
            None => p.to_string(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// As linguagens de script que este PC roda, com o programa: `mjs` (node).
pub fn tipos_disponiveis() -> Vec<(&'static str, String)> {
    TIPOS.iter().filter_map(|t| Some((t.extensao, t.programa()?.file_stem()?.to_string_lossy().into_owned()))).collect()
}

/// Lê um script gravado, como o agente escreveu.
pub fn ler(caminho: &Path) -> Option<String> {
    std::fs::read_to_string(caminho).ok().map(|t| t.trim_start_matches('\u{feff}').to_string())
}

/// O `@playwright/test` que os testes de uma task usam.
pub struct Playwright {
    cli: PathBuf,
    /// A pasta `node_modules` em que ele está.
    modulos: PathBuf,
    /// Onde o projeto responde (`baseURL` dos testes). Pode ser vazio.
    url: String,
}

impl Playwright {
    const CONFIG: &'static str = "playwright.config.cjs";

    /// Procura de onde o script fica para cima (é de lá que o Node resolve o import) e,
    /// se não achar, nos projetos da task e nas subpastas deles (`web/`, `e2e/`).
    pub fn achar(projeto: &Path, membros: &[Membro], url: &str) -> Option<Self> {
        no_path("node")?;
        let subpastas = |p: &Path| std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect::<Vec<_>>();
        let dos_projetos = membros.iter().filter(|m| !m.so_memoria).flat_map(|m| [m.casa.clone(), m.pasta.clone()]).flat_map(|p| [vec![p.clone()], subpastas(&p)].concat());
        projeto.ancestors().map(Path::to_path_buf).chain(dos_projetos).find_map(|p| {
            let modulos = p.join("node_modules");
            let cli = modulos.join("@playwright").join("test").join("cli.js");
            cli.is_file().then(|| Playwright { cli, modulos, url: url.trim().to_string() })
        })
    }

    /// A configuração é do app, e não a do projeto: a pasta dos testes é outra, e o
    /// resultado não pode mudar com os `retries` de lá.
    fn preparar(&self, pasta: &Path) -> Resultado<PathBuf> {
        let evidencias = pasta.parent().unwrap_or(pasta).join("evidencias").join("playwright");
        let config = json!({
            "testDir": ".",
            "testMatch": "**/*.spec.ts",
            "reporter": "line",
            "retries": 0,
            "workers": 1,
            "timeout": 60_000,
            "outputDir": evidencias.display().to_string(),
            "use": { "headless": true, "screenshot": "only-on-failure", "trace": "off" },
        });
        let texto = format!("// Escrito pelo Crivo: muda a cada execução.\nconst c = {config:#};\nif (process.env.CRIVO_URL) c.use.baseURL = process.env.CRIVO_URL;\nmodule.exports = c;\n");
        let caminho = pasta.join(Self::CONFIG);
        armazem::gravar(&caminho, &texto)?;
        // Num projeto com `"type": "module"`, o Node não olharia o NODE_PATH.
        armazem::gravar(&pasta.join("package.json"), "{ \"private\": true, \"type\": \"commonjs\" }\n")?;
        Ok(caminho)
    }

    fn comando(&self, node: &Path, pasta: &Path, arquivo: &str) -> Resultado<Command> {
        let mut cmd = Command::new(node);
        cmd.arg(&self.cli).args(["test", "--config"]).arg(self.preparar(pasta)?).arg(arquivo).env("NODE_PATH", &self.modulos).env("NODE_NO_WARNINGS", "1");
        if !self.url.is_empty() {
            cmd.env("CRIVO_URL", &self.url);
        }
        Ok(cmd)
    }

    /// O Playwright sai com 1 também quando não conseguiu testar (sem navegador, erro no
    /// arquivo): isso não é um critério reprovado.
    pub fn nao_chegou_a_testar(saida: &str) -> bool {
        ["Executable doesn't exist", "No tests found", "Cannot find module", "SyntaxError", "Host system is missing dependencies", "ERR_CONNECTION_REFUSED", "did not expect test"].iter().any(|t| saida.contains(t))
    }

    /// Do relatório inteiro, só o que prova: o primeiro erro de cada teste (com o
    /// esperado e o obtido) e a contagem. O resto (chamadas, trecho do código, caminhos)
    /// empurraria isso para fora da evidência.
    pub fn resumir(saida: &str) -> String {
        let (mut linhas, mut no_erro) = (Vec::new(), false);
        for l in saida.lines().map(str::trim) {
            let contagem = l.split_once(' ').is_some_and(|(n, resto)| n.parse::<u32>().is_ok() && ["passed", "failed", "skipped", "flaky", "did not run"].iter().any(|t| resto.starts_with(t)));
            let codigo = l.split_once('|').is_some_and(|(antes, _)| antes.trim_start_matches('>').trim().parse::<u32>().is_ok());
            let erro = l.split_once(':').is_some_and(|(nome, _)| nome.ends_with("Error") && !nome.contains(' '));
            no_erro = (erro || no_erro) && !contagem && !codigo && l != "Call log:" && !l.starts_with("Error Context:");
            if (no_erro || contagem) && !l.is_empty() {
                linhas.push(l);
            }
        }
        if linhas.is_empty() { saida.to_string() } else { linhas.join("\n") }
    }
}

/// Quem roda os scripts de uma task: a pasta, o ambiente e os ganchos da execução
/// (o PID para o "Parar" e se pediram para parar).
pub struct Rodador<'a> {
    /// Onde está a `.memoria` da task.
    pub projeto: &'a Path,
    /// Onde os scripts rodam: a pasta do código (a cópia dela, se a task tem uma).
    pub codigo: &'a Path,
    /// Só quando o QA testa num projeto que tem o Playwright.
    pub playwright: Option<Playwright>,
    pub task_id: &'a str,
    pub vars: &'a [Variavel],
    pub ao_iniciar: &'a dyn Fn(u32),
    pub deve_parar: &'a dyn Fn() -> bool,
}

impl Rodador<'_> {
    pub fn pasta(&self, subpasta: &str) -> Resultado<PathBuf> {
        Ok(armazem::pasta_task(self.projeto, self.task_id)?.join(subpasta))
    }

    /// Uma execução do script, na pasta do projeto, com o ambiente da task.
    pub fn uma_vez(&self, subpasta: &str, arquivo: &str, tipo: &Tipo, programa: &Path, argumentos: &[String], limite: Option<Duration>) -> Resultado<Verificacao> {
        let mut cmd = match (&self.playwright, tipo.eh_playwright()) {
            (Some(p), true) => p.comando(programa, &self.pasta(subpasta)?, arquivo)?,
            (None, true) => return Err(regra!("O projeto não tem o `@playwright/test` instalado: rode `npm i -D @playwright/test` nele.")),
            _ => {
                let mut c = Command::new(programa);
                c.args(tipo.argumentos).arg(self.pasta(subpasta)?.join(arquivo));
                c
            }
        };
        cmd.args(argumentos)
            .current_dir(self.codigo)
            .envs(AMBIENTE_FIXO.iter().copied())
            .envs(self.vars.iter().map(|v| (v.nome.as_str(), v.valor.as_str())));
        verificacao::rodar_processo(cmd, &comando(self.task_id, subpasta, arquivo), limite, self.ao_iniciar)
    }

    /// Grava um script. O nome do arquivo é do app (`ca-01.mjs`): o agente só escolhe
    /// a linguagem. O de antes, em outra linguagem, sai.
    pub fn gravar(&self, subpasta: &str, nome: &str, tipo: &Tipo, conteudo: &str) -> Resultado<String> {
        let (pasta, base) = (self.pasta(subpasta)?, armazem::slug(nome));
        for outro in TIPOS.iter().chain([&PLAYWRIGHT]).filter(|t| t.extensao != tipo.extensao) {
            let velho = pasta.join(format!("{base}.{}", outro.extensao));
            if velho.is_file() {
                std::fs::remove_file(velho)?;
            }
        }
        let arquivo = format!("{base}.{}", tipo.extensao);
        // O PowerShell do Windows (5.1) só lê UTF-8 com o BOM: sem ele, "Configuração"
        // chegaria estragada ao banco.
        let bom = if tipo.extensao == "ps1" && !conteudo.starts_with('\u{feff}') { "\u{feff}" } else { "" };
        armazem::gravar(&pasta.join(&arquivo), &format!("{bom}{conteudo}"))?;
        Ok(arquivo)
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::modelo::Papel;
    use serde_json::Value;

    #[test]
    fn do_playwright_fica_o_esperado_e_o_obtido() {
        let falhou = "\nRunning 1 test using 1 worker\n\n[1/1] a.spec.ts:2:5 › t\n  1) a.spec.ts:2:5 › t ───\n\n    Error: expect(locator).toHaveText(expected) failed\n\n    Locator:  locator('#x')\n    Expected: \"cheio\"\n    Received: \"vazio\"\n\n    Call log:\n      - waiting for locator('#x')\n\n      1 | import x\n    > 2 | test(\n        |   ^\n        at a.spec.ts:2:110\n\n    Error Context: evidencias/error-context.md\n\n  1 failed\n    a.spec.ts:2:5 › t ───\n";
        assert_eq!(Playwright::resumir(falhou), "Error: expect(locator).toHaveText(expected) failed\nLocator:  locator('#x')\nExpected: \"cheio\"\nReceived: \"vazio\"\n1 failed");
        assert_eq!(Playwright::resumir("Running 1 test using 1 worker\n\n  1 passed (642ms)\n"), "1 passed (642ms)");
        assert_eq!(Playwright::resumir("Executable doesn't exist"), "Executable doesn't exist", "sem nada que reconheça, vai tudo");
    }

    #[test]
    fn os_schemas_aceitam_os_tipos_que_o_app_roda() {
        let schema = |papel| serde_json::from_str::<Value>(crate::equipe::perfil(papel).schema).unwrap();
        let mut esperado: Vec<&str> = TIPOS.iter().map(|t| t.extensao).collect();
        let dos_scripts = schema(Papel::Roteirista)["properties"]["scripts"]["items"]["properties"]["tipo"]["enum"].clone();
        assert_eq!(serde_json::from_value::<Vec<String>>(dos_scripts).unwrap(), esperado);
        esperado.insert(0, "nenhum");
        esperado.push(NOME_PLAYWRIGHT);
        let do_qa = schema(Papel::Qa)["properties"]["resultados"]["items"]["properties"]["script"]["properties"]["tipo"]["enum"].clone();
        assert_eq!(serde_json::from_value::<Vec<String>>(do_qa).unwrap(), esperado);
    }

    #[test]
    fn argumento_no_jeito_de_cada_linguagem() {
        assert_eq!(Tipo::de("mjs").unwrap().argumento("tela", "a b=c"), "--tela=a b=c");
        assert_eq!(Tipo::de("ps1").unwrap().argumento("tela", "-5:x"), "-tela:-5:x");
    }

    /// A conferência aponta o arquivo quebrado, aprova o certo e não executa nada.
    #[test]
    fn sintaxe_sem_rodar() {
        let dir = std::env::temp_dir().join(format!("crivo-sintaxe-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let marca = dir.join("rodou");
        let m = marca.display().to_string().replace('\\', "/");
        let exemplos = [
            ("mjs", format!("import fs from 'node:fs'; fs.writeFileSync('{m}', 'x');"), "const = 1;"),
            ("py", format!("open('{m}', 'w').write('é')"), "def x(:"),
            ("sh", format!("echo x > '{m}'"), "if then"),
            ("ps1", format!("Set-Content '{m}' 'x'"), "if ( {"),
            ("php", format!("<?php file_put_contents('{m}', 'x');"), "<?php $a = ;"),
            ("rb", format!("File.write('{m}', 'x')"), "def x("),
        ];
        for (extensao, certo, errado) in exemplos {
            let tipo = Tipo::de(extensao).unwrap();
            if tipo.programa().is_none() {
                continue; // este PC não tem a linguagem
            }
            let arquivo = dir.join(format!("a.{extensao}"));
            std::fs::write(&arquivo, certo).unwrap();
            assert_eq!(tipo.erro_de_sintaxe(&arquivo), "", "{extensao}");
            std::fs::write(&arquivo, errado).unwrap();
            assert_ne!(tipo.erro_de_sintaxe(&arquivo), "", "{extensao}");
        }
        assert!(!marca.exists(), "conferir não roda o script");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
