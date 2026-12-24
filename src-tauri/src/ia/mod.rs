//! Contrato da inteligência: três tarefas curtas. `nuvem` usa o modelo, do Claude ou do Gemini; `local` é o plano B
//! simples quando não há chave ou o modelo falha.

mod claude;
mod gemini;
pub mod local;
pub mod nuvem;

use async_trait::async_trait;
use schemars::JsonSchema;
use serde::Deserialize;

use crate::erro::Resultado;

/// Aumente ao mudar o pedido de resumo: os resumos guardados são refeitos.
pub const VERSAO_RESUMO: i64 = 1;

#[async_trait]
pub trait Ia: Send + Sync {
    fn modelo(&self) -> &str;
    async fn resumir(&self, p: &PedidoResumo) -> Resultado<(Resumo, Uso)>;
    async fn ajustar(&self, p: &PedidoAjuste) -> Resultado<(String, Uso)>;
    async fn interpretar(&self, p: &PedidoRegra) -> Resultado<(RegraLida, Uso)>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Uso {
    pub entrada: i64,
    pub saida: i64,
}

#[derive(Debug, Clone)]
pub struct Fala {
    pub quem: String,
    pub texto: String,
}

#[derive(Debug, Clone)]
pub struct PedidoResumo {
    /// Ex.: "slack, #site"
    pub origem: String,
    pub titulo: String,
    pub falas: Vec<Fala>,
    /// Regras escritas em vigor: id e instrução.
    pub regras: Vec<(i64, String)>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct Resumo {
    /// Tema em até 4 palavras.
    pub assunto: String,
    /// O que esperam do usuário, em uma pergunta ou frase de até 9 palavras.
    pub pedido: String,
    /// Contexto e prazo em até 2 frases curtas. Vazio se o pedido já diz tudo.
    pub detalhe: String,
    /// Só as regras que se aplicam a esta conversa.
    pub regras: Vec<RegraAplicada>,
}

#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub struct RegraAplicada {
    pub id: i64,
    /// true se a regra traz a conversa para a pilha, false se tira.
    pub entra: bool,
}

#[derive(Debug, Clone)]
pub struct PedidoAjuste {
    pub origem: String,
    pub falas: Vec<Fala>,
    pub rascunho: String,
    pub anterior: String,
    pub mudanca: String,
    /// Respostas que o usuário já aprovou, para o modelo pegar o jeito dele.
    pub aprovadas: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct PedidoRegra {
    pub pedido: String,
    pub hoje: String,
    pub conversas: Vec<ConversaCurta>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ConversaCurta {
    pub id: i64,
    pub origem: String,
    pub quem: String,
    pub texto: String,
}

#[derive(Debug, Clone, Default, Deserialize, JsonSchema)]
pub struct RegraLida {
    /// Nome curto da regra, até 7 palavras.
    pub nome: String,
    /// Condição ou prazo em até 5 palavras, ou vazio.
    pub nota: String,
    /// A regra reescrita para ser entendida sozinha, sem depender da data de hoje.
    pub instrucao: String,
    /// Último dia em que vale, como AAAA-MM-DD, ou null se não tem prazo.
    pub ultimo_dia: Option<String>,
    /// Ids das conversas que o pedido manda trazer.
    pub entram: Vec<i64>,
    /// Ids das conversas que o pedido manda tirar.
    pub saem: Vec<i64>,
}
