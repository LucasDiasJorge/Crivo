//! Aparência do app: o tema (cores), o modo (claro/escuro) e, no tema Vidro, o
//! efeito de transparência da janela do Windows (Mica ou Acrílico).
//!
//! Quem faz o quê:
//! - **Rust** (aqui): guarda a escolha em `aparencia.json`, na pasta de dados do
//!   app, e aplica o que é da janela: o tema da barra de título e o efeito.
//! - **CSS** (`ui/styles/temas.css`): as cores de cada tema, escolhidas pelos
//!   atributos `data-tema` e `data-modo` do `<html>`.
//! - **TS** (`src/tema-inicial.ts`): põe esses atributos antes da primeira pintura,
//!   lendo `window.__APARENCIA__`, que o Rust injeta na página (`script_inicial`).
//!
//! Por que injetar em vez de o front perguntar? Pedir ao Rust por `invoke` leva
//! alguns milissegundos: a tela piscaria no tema padrão antes de trocar.
//!
//! A transparência só existe se a janela nascer transparente (`main.rs` cria a
//! janela com `.transparent(true)`). Nos temas opacos, o CSS pinta um fundo
//! sólido por cima e ninguém percebe.

use std::path::Path;

use serde::{Deserialize, Serialize};
use tauri::utils::config::WindowEffectsConfig;
use tauri::window::{Effect, EffectsBuilder};
use tauri::{Theme, WebviewWindow};

use crate::armazem;
use crate::erro::Resultado;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Tema {
    /// Só preto, branco e cinzas. Nenhuma cor.
    PretoBranco,
    /// O Preto e branco com verde, amarelo e vermelho, só nos estados (o padrão).
    // Os temas que saíram do app: quem tinha um deles salvo cai no padrão, sem perder
    // o modo e o idioma (um valor desconhecido invalidaria o arquivo inteiro).
    #[default]
    #[serde(alias = "quente", alias = "grafite", alias = "floresta")]
    MinimoPlus,
    /// Janela translúcida do Windows 11, no estilo Fluent.
    Vidro,
    /// Violeta no claro, turquesa no escuro.
    Aurora,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Modo {
    /// Segue o claro/escuro do sistema operacional.
    #[default]
    Sistema,
    Claro,
    Escuro,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Efeito {
    /// O papel de parede desfocado e tingido (o fundo padrão das janelas do Windows 11).
    #[default]
    Mica,
    /// Mais transparente: mostra, desfocado, o que está atrás da janela.
    Acrilico,
}

/// A escolha do dev. Espelho em `src/tema-inicial.ts` (`interface Aparencia`).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct Aparencia {
    pub tema: Tema,
    pub modo: Modo,
    pub efeito: Efeito,
    /// O idioma da tela e das respostas dos agentes (i18n.rs).
    pub idioma: crate::i18n::Idioma,
}

fn arquivo(dir_app: &Path) -> std::path::PathBuf {
    dir_app.join("aparencia.json")
}

/// Lê a escolha salva. Arquivo ausente ou ilegível = o padrão (nunca trava o app).
pub fn ler(dir_app: &Path) -> Aparencia {
    serde_json::from_str(&armazem::ler_ou_vazio(&arquivo(dir_app))).unwrap_or_default()
}

pub fn gravar(dir_app: &Path, aparencia: &Aparencia) -> Resultado<()> {
    armazem::gravar(&arquivo(dir_app), &serde_json::to_string_pretty(aparencia)?)
}

/// O JavaScript que roda na página antes de qualquer outro: deixa a escolha em
/// `window.__APARENCIA__` para o `tema-inicial.js` aplicar sem esperar o Rust.
/// (JSON é JavaScript válido, então basta serializar.)
pub fn script_inicial(aparencia: &Aparencia) -> String {
    let json = serde_json::to_string(aparencia).unwrap_or_else(|_| "null".into());
    format!("window.__APARENCIA__ = {json};")
}

/// O tema da janela (barra de título, bordas). `None` = seguir o sistema.
pub fn tema_da_janela(aparencia: &Aparencia) -> Option<Theme> {
    match aparencia.modo {
        Modo::Sistema => None,
        Modo::Claro => Some(Theme::Light),
        Modo::Escuro => Some(Theme::Dark),
    }
}

/// O efeito de transparência, só no tema Vidro.
pub fn efeito_da_janela(aparencia: &Aparencia) -> Option<Effect> {
    if aparencia.tema != Tema::Vidro {
        return None;
    }
    Some(match (aparencia.efeito, aparencia.modo) {
        (Efeito::Mica, Modo::Sistema) => Effect::Mica,
        (Efeito::Mica, Modo::Claro) => Effect::MicaLight,
        (Efeito::Mica, Modo::Escuro) => Effect::MicaDark,
        // O acrílico segue o tema da janela, definido por `tema_da_janela`.
        (Efeito::Acrilico, _) => Effect::Acrylic,
    })
}

/// Aplica na janela: tema da barra de título e efeito (ou nenhum efeito).
/// Pode ser chamada de qualquer thread: o Tauri leva o pedido à thread da janela.
pub fn aplicar(janela: &WebviewWindow, aparencia: &Aparencia) -> Resultado<()> {
    janela.set_theme(tema_da_janela(aparencia))?;
    match efeito_da_janela(aparencia) {
        Some(efeito) => janela.set_effects(EffectsBuilder::new().effect(efeito).build())?,
        // `None` sozinho não diz de que tipo é a "ausência"; o turbofish `::<…>` diz.
        None => janela.set_effects(None::<WindowEffectsConfig>)?,
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_o_vidro_tem_efeito() {
        let mut a = Aparencia::default();
        assert!(efeito_da_janela(&a).is_none());
        a.tema = Tema::PretoBranco;
        assert!(efeito_da_janela(&a).is_none());
        a.tema = Tema::Vidro;
        assert!(matches!(efeito_da_janela(&a), Some(Effect::Mica)));
        a.modo = Modo::Escuro;
        assert!(matches!(efeito_da_janela(&a), Some(Effect::MicaDark)));
        a.efeito = Efeito::Acrilico;
        assert!(matches!(efeito_da_janela(&a), Some(Effect::Acrylic)));
    }

    #[test]
    fn modo_sistema_nao_forca_o_tema_da_janela() {
        assert_eq!(tema_da_janela(&Aparencia::default()), None);
        let escuro = Aparencia { modo: Modo::Escuro, ..Default::default() };
        assert_eq!(tema_da_janela(&escuro), Some(Theme::Dark));
    }

    #[test]
    fn script_inicial_e_javascript_com_o_json() {
        let a = Aparencia { tema: Tema::PretoBranco, modo: Modo::Claro, efeito: Efeito::Mica, ..Default::default() };
        // O nome vai para o `data-tema` do CSS.
        assert_eq!(serde_json::to_string(&Tema::MinimoPlus).unwrap(), r#""minimo_plus""#);
        assert_eq!(script_inicial(&a), r#"window.__APARENCIA__ = {"tema":"preto_branco","modo":"claro","efeito":"mica","idioma":"pt"};"#);
    }

    #[test]
    fn tema_que_saiu_do_app_vira_o_padrao_e_mantem_o_resto() {
        for tema in ["quente", "grafite", "floresta"] {
            let salvo = format!(r#"{{"tema":"{tema}","modo":"escuro","efeito":"mica","idioma":"es"}}"#);
            let a: Aparencia = serde_json::from_str(&salvo).unwrap();
            assert_eq!(a, Aparencia { tema: Tema::MinimoPlus, modo: Modo::Escuro, idioma: crate::i18n::Idioma::Es, ..Default::default() });
        }
    }

    #[test]
    fn arquivo_ilegivel_volta_ao_padrao() {
        let dir = std::env::temp_dir().join(format!("tfl-aparencia-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(arquivo(&dir), "{ não é json").unwrap();
        assert_eq!(ler(&dir), Aparencia::default());
        let vidro = Aparencia { tema: Tema::Vidro, ..Default::default() };
        gravar(&dir, &vidro).unwrap();
        assert_eq!(ler(&dir), vidro);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
