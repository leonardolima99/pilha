//! SDK próprio da API REST v3 do Jira Cloud. Só o que é do Jira mora aqui.
//! O README diz qual arquivo mexer quando a API mudar.

pub mod adf;
mod cliente;
mod erro;
mod rotas;
mod tipos;

pub use cliente::{normalizar_site, Cliente, Credencial};
pub use erro::{Erro, Resultado};
pub use tipos::{Comentario, Mencao, NovoComentario, Ticket, Usuario, Visibilidade};
