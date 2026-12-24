use crate::ia::Uso;
use serde::{Serialize, Serializer};

pub type Resultado<T> = Result<T, Erro>;

#[derive(Debug, thiserror::Error)]
pub enum Erro {
    #[error("Erro no banco local: {0}")]
    Banco(#[from] rusqlite::Error),
    #[error("Erro de arquivo: {0}")]
    Arquivo(#[from] std::io::Error),
    #[error("O sistema não liberou as senhas guardadas.")]
    Cofre(#[from] keyring::Error),
    #[error("{0}")]
    Canal(String),
    #[error("{0}")]
    Ia(String),
    /// O modelo funciona, mas não resolveu esta conversa. Tentar de novo dá no mesmo.
    /// Os tokens foram gastos do mesmo jeito, por isso o consumo vem junto.
    #[error("{0}")]
    IaConversa(String, Uso),
    #[error("{0}")]
    Pedido(String),
}

/// A interface recebe só a frase pronta para mostrar.
impl Serialize for Erro {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}
