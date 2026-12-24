//! O que todo script que o app roda tem em comum, seja teste do QA (`scripts_qa.rs`)
//! ou script pedido por você no fim da task (`scripts_da_task.rs`): as linguagens
//! que este PC roda, o ambiente sempre igual, onde o arquivo fica e a execução.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use crate::ambiente::Variavel;
use crate::armazem;
use crate::copilot::no_path;
use crate::erro::Resultado;
use crate::modelo::Verificacao;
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
    argumentos: &'static [&'static str],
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

impl Tipo {
    pub fn de(extensao: &str) -> Option<&'static Tipo> {
        TIPOS.iter().find(|t| t.extensao == extensao)
    }

    /// A linguagem de um arquivo (`ca-01.mjs`), pela extensão.
    pub fn do_arquivo(arquivo: &str) -> Option<&'static Tipo> {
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
    let programa = tipo.and_then(|t| t.programa()).and_then(|p| p.file_stem().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default();
    let argumentos = tipo.map(|t| t.argumentos.join(" ")).unwrap_or_default();
    [programa, argumentos, caminho_relativo(task_id, subpasta, arquivo)].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ")
}

/// As linguagens de script que este PC roda, com o programa: `mjs` (node).
pub fn tipos_disponiveis() -> Vec<(&'static str, String)> {
    TIPOS.iter().filter_map(|t| Some((t.extensao, t.programa()?.file_stem()?.to_string_lossy().into_owned()))).collect()
}

/// Lê um script gravado, como o agente escreveu.
pub fn ler(caminho: &Path) -> Option<String> {
    std::fs::read_to_string(caminho).ok().map(|t| t.trim_start_matches('\u{feff}').to_string())
}

/// Quem roda os scripts de uma task: a pasta, o ambiente e os ganchos da execução
/// (o PID para o "Parar" e se pediram para parar).
pub struct Rodador<'a> {
    pub projeto: &'a Path,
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
        let mut cmd = Command::new(programa);
        cmd.args(tipo.argumentos)
            .arg(self.pasta(subpasta)?.join(arquivo))
            .args(argumentos)
            .current_dir(self.projeto)
            .envs(AMBIENTE_FIXO.iter().copied())
            .envs(self.vars.iter().map(|v| (v.nome.as_str(), v.valor.as_str())));
        verificacao::rodar_processo(cmd, &comando(self.task_id, subpasta, arquivo), limite, self.ao_iniciar)
    }

    /// Grava um script. O nome do arquivo é do app (`ca-01.mjs`): o agente só escolhe
    /// a linguagem. O de antes, em outra linguagem, sai.
    pub fn gravar(&self, subpasta: &str, nome: &str, tipo: &Tipo, conteudo: &str) -> Resultado<String> {
        let (pasta, base) = (self.pasta(subpasta)?, armazem::slug(nome));
        for outro in TIPOS.iter().filter(|t| t.extensao != tipo.extensao) {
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
    fn os_schemas_aceitam_os_tipos_que_o_app_roda() {
        let schema = |papel| serde_json::from_str::<Value>(crate::equipe::perfil(papel).schema).unwrap();
        let mut esperado: Vec<&str> = TIPOS.iter().map(|t| t.extensao).collect();
        let dos_scripts = schema(Papel::Roteirista)["properties"]["scripts"]["items"]["properties"]["tipo"]["enum"].clone();
        assert_eq!(serde_json::from_value::<Vec<String>>(dos_scripts).unwrap(), esperado);
        esperado.insert(0, "nenhum");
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
