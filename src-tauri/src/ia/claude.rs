//! Claude, pelo SDK oficial.

use std::time::Duration;

use anthropic::types::beta::messages::{
    BetaEffortLevel, BetaFallbacksParam, BetaJsonOutputFormat, BetaMessageParam, BetaOutputConfig, BetaStopReason,
    MessageCreateParams,
};
use anthropic::{ApiErrorKind, CallError, Client};
use schemars::JsonSchema;

use super::Uso;
use crate::erro::{Erro, Resultado};

pub struct Claude {
    cliente: Client,
    modelo: String,
}

impl Claude {
    pub fn novo(chave: &str, modelo: &str) -> Resultado<Self> {
        let cliente = Client::builder()
            .api_key(chave)
            .timeout(Duration::from_secs(60))
            .build()
            .map_err(|e| Erro::Ia(format!("Não deu para preparar o modelo: {e}")))?;
        Ok(Self { cliente, modelo: modelo.into() })
    }

    pub async fn pedir_texto(&self, sistema: &str, texto: String) -> Resultado<(String, Uso)> {
        self.pedir(sistema, texto, None).await
    }

    pub async fn pedir_dados<T: JsonSchema>(&self, sistema: &str, texto: String) -> Resultado<(String, Uso)> {
        self.pedir(sistema, texto, Some(BetaJsonOutputFormat::for_type::<T>())).await
    }

    async fn pedir(&self, sistema: &str, texto: String, formato: Option<BetaJsonOutputFormat>) -> Resultado<(String, Uso)> {
        // Tarefas curtas: esforço baixo responde rápido e gasta pouco
        let mut saida = BetaOutputConfig::new().effort(BetaEffortLevel::Low);
        if let Some(f) = formato {
            saida = saida.format(f);
        }
        let params = MessageCreateParams::new(self.modelo.as_str(), [BetaMessageParam::user(texto)], 8000)
            .system(sistema)
            .output_config(saida)
            // Se o modelo recusar por engano, o serviço tenta outro na mesma chamada
            .add_beta("server-side-fallback-2026-07-01")
            .fallbacks(BetaFallbacksParam::Default);
        let resposta = self.cliente.beta().messages().create(params).await.map_err(traduzir)?;
        let uso = Uso { entrada: resposta.usage.input_tokens, saida: resposta.usage.output_tokens };
        match resposta.stop_reason {
            Some(BetaStopReason::EndTurn) => {}
            Some(BetaStopReason::Refusal) => return Err(Erro::IaConversa("O modelo recusou esta mensagem.".into(), uso)),
            _ => return Err(Erro::IaConversa("O modelo não terminou a resposta.".into(), uso)),
        }
        Ok((resposta.text().to_string(), uso))
    }
}

fn traduzir(e: CallError) -> Erro {
    Erro::Ia(match &e {
        CallError::Api(a) => match a.kind() {
            ApiErrorKind::Authentication | ApiErrorKind::PermissionDenied => "A chave do modelo não foi aceita.".into(),
            ApiErrorKind::RateLimit => "O limite de uso do modelo foi atingido agora.".into(),
            ApiErrorKind::PaymentRequired => "A conta do modelo está sem créditos.".into(),
            _ => format!("O modelo devolveu um erro: {a}"),
        },
        CallError::Timeout(_) => "O modelo demorou demais.".into(),
        CallError::Connection(_) => "Sem conexão com o modelo.".into(),
        _ => format!("Falha ao falar com o modelo: {e}"),
    })
}
