//! Senhas e tokens no cofre do sistema (Keychain no Mac, Secret Service no Linux).

use crate::erro::Resultado;

const SERVICO: &str = "dev.dreamforge.pilha";
pub const CHAVE_IA: &str = "ia";
/// Um token da Atlassian vale para todos os sites da mesma conta.
pub const TOKEN_JIRA: &str = "jira";

pub fn ler(nome: &str) -> Resultado<Option<String>> {
    match keyring::Entry::new(SERVICO, nome)?.get_password() {
        Ok(v) => Ok(Some(v)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

pub fn guardar(nome: &str, valor: &str) -> Resultado<()> {
    Ok(keyring::Entry::new(SERVICO, nome)?.set_password(valor)?)
}

pub fn apagar(nome: &str) -> Resultado<()> {
    match keyring::Entry::new(SERVICO, nome)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e.into()),
    }
}
