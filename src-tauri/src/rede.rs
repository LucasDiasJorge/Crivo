//! HTTPS para fora (GitHub e Jira).
//!
//! O `ureq` confia só na lista de certificados que vem embutida nele. Num PC em
//! que o antivírus ou o proxy da empresa inspeciona o HTTPS, quem assina é um
//! certificado instalado no sistema, e toda chamada falharia. Aqui valem as duas
//! listas: a embutida e a do sistema (a que o navegador usa).

use std::sync::{Arc, OnceLock};

use rustls::{ClientConfig, RootCertStore};

/// O cliente HTTP para endereços de fora. Um só: as conexões são reaproveitadas.
pub fn agente() -> &'static ureq::Agent {
    static AGENTE: OnceLock<ureq::Agent> = OnceLock::new();
    AGENTE.get_or_init(|| {
        // O `ring` é o provedor que o ureq já usa. Está obsoleto no rustls só por
        // não ter algoritmos pós-quânticos; o outro exigiria compilar C no Windows.
        #[allow(deprecated)]
        let config = ClientConfig::builder_with_provider(rustls::crypto::ring::default_provider().into())
            .with_safe_default_protocol_versions()
            .expect("o provedor ring aceita TLS 1.2 e 1.3")
            .with_root_certificates(certificados())
            .with_no_client_auth();
        // Só nos testes: a máquina deles pode ter a internet só pelo proxy. No app não,
        // porque o ureq não respeita o NO_PROXY e um Jira interno deixaria de abrir.
        ureq::AgentBuilder::new().try_proxy_from_env(cfg!(test)).tls_config(Arc::new(config)).build()
    })
}

fn certificados() -> RootCertStore {
    let mut lista = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    // Um certificado do sistema que não dá para ler é pulado: os outros valem.
    lista.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
    lista
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_lista_embutida_vale_sempre() {
        assert!(certificados().len() >= webpki_roots::TLS_SERVER_ROOTS.len());
        agente(); // monta sem panic
    }
}
