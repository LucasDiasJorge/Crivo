//! "Manter conectado": celulares que continuam entrando no acesso remoto
//! mesmo depois que o código de pareamento muda.
//!
//! Sem isto, o celular guarda o código de pareamento, e ele deixa de valer toda
//! vez que o acesso é religado no PC (cada "Ligar" gera um código novo).
//!
//! Como funciona:
//! 1. o celular conecta com o código do momento e, se você marcou "Manter
//!    conectado", pede um **token** (`POST /api/manter_conectado`, em remoto.rs);
//! 2. o PC sorteia 32 bytes, devolve o token UMA vez e guarda só o hash dele
//!    (SHA-256) em `aparelhos.json`, na pasta de dados do app;
//! 3. dali em diante o celular manda o token no lugar do código, e
//!    `remoto::atender` aceita o código do momento OU um token guardado;
//! 4. no PC, em Celular, aparecem os aparelhos, e "Desconectar" apaga o
//!    hash: o token daquele celular deixa de valer na hora.
//!
//! Guardar só o hash: quem ler o arquivo não consegue se passar pelo celular.
//! O acesso continua precisando estar ligado no PC (Celular › Ligar).

use std::path::Path;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::erro::Resultado;
use crate::regra;

const ARQUIVO: &str = "aparelhos.json";
/// Começo de todo token: o diferencia do código de pareamento (8 letras).
pub const PREFIXO: &str = "crivo_";
/// Um nome de aparelho maior que isto é cortado (vem do celular).
const NOME_MAXIMO: usize = 60;

/// Os pedidos do celular chegam em threads diferentes: uma trava por vez no
/// arquivo, para dois pedidos não gravarem por cima um do outro.
static TRAVA: Mutex<()> = Mutex::new(());

/// Um aparelho, como fica no arquivo.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Aparelho {
    id: String,
    nome: String,
    /// SHA-256 do token, em hexadecimal. O token mesmo só o celular tem.
    hash: String,
    criado_em: String,
    usado_em: String,
}

/// Um aparelho, como vai para a tela (sem o hash).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct AparelhoNaTela {
    pub id: String,
    pub nome: String,
    pub criado_em: String,
    pub usado_em: String,
}

fn agora() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%:z").to_string()
}

fn hash(token: &str) -> String {
    Sha256::digest(token.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

fn ler(dir: &Path) -> Vec<Aparelho> {
    std::fs::read_to_string(dir.join(ARQUIVO)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn gravar(dir: &Path, lista: &[Aparelho]) -> Resultado<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join(ARQUIVO), serde_json::to_string_pretty(lista)?)?;
    Ok(())
}

/// Cria o token de um aparelho novo. Devolve o token (a única vez que ele aparece).
pub fn novo(dir: &Path, nome: &str) -> Resultado<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| regra!("Sem números aleatórios do sistema: {e}"))?;
    let token = format!("{PREFIXO}{}", bytes.iter().map(|b| format!("{b:02x}")).collect::<String>());
    let hash = hash(&token);
    let nome: String = nome.trim().chars().take(NOME_MAXIMO).collect();

    let _trava = TRAVA.lock().unwrap_or_else(|e| e.into_inner());
    let mut lista = ler(dir);
    lista.push(Aparelho {
        // Os 8 primeiros do hash: identifica sem revelar o token.
        id: hash[..8].to_string(),
        nome: if nome.is_empty() { "Celular".into() } else { nome },
        hash,
        criado_em: agora(),
        usado_em: agora(),
    });
    gravar(dir, &lista)?;
    Ok(token)
}

/// O token é de um aparelho guardado? Anota o uso (no máximo uma vez por minuto,
/// porque o celular chama o PC a cada segundo enquanto acompanha uma execução).
pub fn conferir(dir: &Path, token: &str) -> bool {
    if !token.starts_with(PREFIXO) {
        return false;
    }
    let procurado = hash(token);
    let _trava = TRAVA.lock().unwrap_or_else(|e| e.into_inner());
    let mut lista = ler(dir);
    let Some(aparelho) = lista.iter_mut().find(|a| a.hash == procurado) else {
        return false;
    };
    let agora = agora();
    // "2026-12-20T10:31" (até o minuto) igual? Então nem grava.
    if aparelho.usado_em.get(..16) != agora.get(..16) {
        aparelho.usado_em = agora;
        let _ = gravar(dir, &lista);
    }
    true
}

/// Os aparelhos que ficam conectados, do mais novo para o mais antigo.
pub fn listar(dir: &Path) -> Vec<AparelhoNaTela> {
    let _trava = TRAVA.lock().unwrap_or_else(|e| e.into_inner());
    let mut lista: Vec<AparelhoNaTela> = ler(dir)
        .into_iter()
        .map(|a| AparelhoNaTela { id: a.id, nome: a.nome, criado_em: a.criado_em, usado_em: a.usado_em })
        .collect();
    lista.sort_by(|a, b| b.criado_em.cmp(&a.criado_em));
    lista
}

/// Desconecta um aparelho pelo id (botão "Desconectar", no PC).
pub fn esquecer(dir: &Path, id: &str) -> Resultado<()> {
    let _trava = TRAVA.lock().unwrap_or_else(|e| e.into_inner());
    let mut lista = ler(dir);
    let antes = lista.len();
    lista.retain(|a| a.id != id);
    if lista.len() == antes {
        return Err(regra!("Aparelho não encontrado."));
    }
    gravar(dir, &lista)
}

/// Desconecta o aparelho dono deste token (o celular, ao "Trocar de PC").
pub fn esquecer_pelo_token(dir: &Path, token: &str) -> Resultado<()> {
    let procurado = hash(token);
    let _trava = TRAVA.lock().unwrap_or_else(|e| e.into_inner());
    let mut lista = ler(dir);
    lista.retain(|a| a.hash != procurado);
    gravar(dir, &lista)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn pasta_temporaria(nome: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("crivo-aparelhos-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn token_novo_vale_e_o_arquivo_guarda_so_o_hash() {
        let dir = pasta_temporaria("novo");
        let token = novo(&dir, "motorola edge").unwrap();
        assert!(token.starts_with(PREFIXO) && token.len() == PREFIXO.len() + 64);
        assert!(conferir(&dir, &token));
        assert!(!conferir(&dir, &format!("{token}0")));
        // O código de pareamento nunca é confundido com um token.
        assert!(!conferir(&dir, "K7QM-2XDP"));
        let arquivo = std::fs::read_to_string(dir.join(ARQUIVO)).unwrap();
        assert!(!arquivo.contains(&token[PREFIXO.len()..]), "o token não pode ficar no arquivo");
        let lista = listar(&dir);
        assert_eq!(lista.len(), 1);
        assert_eq!(lista[0].nome, "motorola edge");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn desconectar_faz_o_token_parar_de_valer() {
        let dir = pasta_temporaria("esquecer");
        let a = novo(&dir, "").unwrap();
        let b = novo(&dir, "tablet").unwrap();
        let id_a = listar(&dir).into_iter().find(|x| x.nome == "Celular").unwrap().id;
        esquecer(&dir, &id_a).unwrap();
        assert!(!conferir(&dir, &a));
        assert!(conferir(&dir, &b));
        assert!(esquecer(&dir, &id_a).is_err());
        esquecer_pelo_token(&dir, &b).unwrap();
        assert!(!conferir(&dir, &b));
        assert!(listar(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
