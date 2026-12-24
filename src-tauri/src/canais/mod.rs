//! Contrato de um canal. Para conectar um serviço novo: criar um módulo aqui, implementar
//! `Canal` e registrá-lo em `abrir`. Banco, filtro, IA e interface não mudam.

pub mod exemplo;
pub mod jira;

use std::sync::Arc;

use async_trait::async_trait;

use crate::cofre;
use crate::dominio::{Motivo, TipoCanal};
use crate::erro::{Erro, Resultado};

#[async_trait]
pub trait Canal: Send + Sync {
    /// Mensagens novas depois do `cursor`. Repetir uma mensagem é seguro: o banco ignora duplicatas.
    async fn buscar(&self, cursor: Option<&str>) -> Resultado<Lote>;

    /// Publica a resposta em nome do usuário e devolve o id dela no serviço.
    /// `mencionar` é quem deve ser avisado, no jeito próprio do serviço.
    async fn responder(&self, conversa_externa: &str, texto: &str, mencionar: Option<&Pessoa>) -> Resultado<String>;
}

/// Autor cuja conta não existe mais: não dá para mencionar.
pub const CONTA_APAGADA: &str = "apagada";

#[derive(Debug, Clone, PartialEq)]
pub struct Pessoa {
    pub externo_id: String,
    pub nome: String,
}

#[derive(Debug, Default)]
pub struct Lote {
    pub mensagens: Vec<Recebida>,
    /// Conversa e suas etiquetas atuais, mesmo sem mensagem nova. Só para canais que têm etiquetas.
    pub etiquetas: Vec<(String, Vec<String>)>,
    /// Gravado só depois que as mensagens foram salvas.
    pub cursor: Option<String>,
}

/// Mensagem já traduzida do formato do serviço para o da Pilha.
#[derive(Debug, Clone)]
pub struct Recebida {
    pub conversa_externa: String,
    pub lugar: String,
    pub titulo: String,
    pub url: Option<String>,
    pub externo_id: String,
    pub autor_externo: String,
    pub autor: String,
    pub minha: bool,
    pub motivo: Motivo,
    pub texto: String,
    pub criada_em: i64,
}

#[derive(Debug, Clone)]
pub struct Conta {
    pub id: i64,
    pub canal: TipoCanal,
    pub nome: String,
    pub exemplo: bool,
    pub cursor: Option<String>,
    /// JSON próprio de cada canal, sem segredos.
    pub config: String,
}

/// Pode ler o cofre, que às vezes espera por você: chamar fora da linha assíncrona.
pub fn abrir(conta: &Conta) -> Resultado<Arc<dyn Canal>> {
    if conta.exemplo {
        return Ok(Arc::new(exemplo::Exemplo { canal: conta.canal }));
    }
    match conta.canal {
        TipoCanal::Jira => {
            let config = serde_json::from_str(&conta.config).map_err(|_| falta_token())?;
            let token = cofre::ler(cofre::TOKEN_JIRA)?.ok_or_else(falta_token)?;
            Ok(Arc::new(jira::Jira::novo(&conta.nome, config, token)?))
        }
        outro => Err(Erro::Canal(format!("O canal {} ainda não tem conexão.", outro.texto()))),
    }
}

fn falta_token() -> Erro {
    Erro::Canal("Falta o token. Conecte de novo em Ajustes.".into())
}
