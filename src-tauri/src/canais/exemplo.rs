//! Canal de demonstração: mensagens fictícias para usar o app antes de conectar um serviço real.

use async_trait::async_trait;
use chrono::{Duration, Local, NaiveTime, TimeZone};
use serde::Deserialize;

use super::{Canal, Lote, Pessoa, Recebida};
use crate::dominio::{Motivo, TipoCanal};
use crate::erro::Resultado;

pub struct Exemplo {
    pub canal: TipoCanal,
}

#[derive(Deserialize)]
pub struct Semente {
    pub id: String,
    pub canal: TipoCanal,
    pub lugar: String,
    pub motivo: Motivo,
    pub assunto: String,
    pub pedido: String,
    pub detalhe: String,
    falas: Vec<Fala>,
}
#[derive(Deserialize)]
struct Fala {
    quem: String,
    hora: String,
    texto: String,
}

pub fn sementes() -> Vec<Semente> {
    serde_json::from_str(include_str!("exemplo.json")).expect("exemplo.json é validado em teste")
}

/// Tudo no passado: antes das 11h30, os horários de "hoje" viram os de ontem.
fn horario(hora: &str) -> i64 {
    let agora = Local::now();
    let cedo = agora.time() < NaiveTime::from_hms_opt(11, 30, 0).unwrap_or_default();
    let hoje = agora.date_naive() - Duration::days(i64::from(cedo));
    let (dia, hora) = match NaiveTime::parse_from_str(hora, "%H:%M") {
        Ok(h) => (hoje, h),
        Err(_) => (hoje - Duration::days(1), NaiveTime::from_hms_opt(17, 30, 0).unwrap_or_default()),
    };
    Local.from_local_datetime(&dia.and_time(hora)).earliest().map_or(0, |d| d.timestamp_millis())
}

#[async_trait]
impl Canal for Exemplo {
    async fn buscar(&self, cursor: Option<&str>) -> Resultado<Lote> {
        if cursor.is_some() {
            return Ok(Lote { cursor: cursor.map(Into::into), ..Lote::default() });
        }
        let mensagens = sementes()
            .into_iter()
            .filter(|s| s.canal == self.canal)
            .flat_map(|s| {
                let Semente { id, lugar, motivo, assunto, falas, .. } = s;
                falas.into_iter().enumerate().map(move |(i, f)| Recebida {
                    conversa_externa: id.clone(),
                    lugar: lugar.clone(),
                    titulo: assunto.clone(),
                    url: None,
                    externo_id: format!("{id}-{i}"),
                    minha: f.quem == "Você",
                    autor_externo: f.quem.clone(),
                    autor: f.quem,
                    motivo,
                    texto: f.texto,
                    criada_em: horario(&f.hora),
                })
            })
            .collect();
        Ok(Lote { mensagens, cursor: Some("lido".into()), ..Lote::default() })
    }

    async fn responder(&self, conversa_externa: &str, _texto: &str, _mencionar: Option<&Pessoa>) -> Resultado<String> {
        Ok(format!("{conversa_externa}-simulada"))
    }
}
