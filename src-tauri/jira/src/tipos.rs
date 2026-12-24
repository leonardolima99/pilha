//! Formatos da API. Só o que é indispensável é obrigatório: campo novo ou ausente não quebra a leitura.

use chrono::DateTime;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::adf;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Usuario {
    pub account_id: String,
    #[serde(default)]
    pub display_name: String,
    /// "atlassian" (pessoa), "app" (automação) ou "customer".
    #[serde(default)]
    pub account_type: String,
}

impl Usuario {
    pub fn automatico(&self) -> bool {
        self.account_type == "app"
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Ticket {
    pub id: String,
    pub key: String,
    pub fields: Campos,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Campos {
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub labels: Vec<String>,
    pub assignee: Option<Usuario>,
    pub reporter: Option<Usuario>,
}

/// Campos pedidos na busca. Deve acompanhar `Campos`.
pub(crate) const CAMPOS: &str = "summary,labels,assignee,reporter";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Comentario {
    pub id: String,
    /// Ausente quando a conta foi apagada.
    pub author: Option<Usuario>,
    #[serde(default)]
    pub body: Value,
    #[serde(deserialize_with = "horario")]
    pub created: i64,
    /// `false` é nota interna do Jira Service Management.
    #[serde(default = "sim")]
    pub jsd_public: bool,
    pub visibility: Option<Visibilidade>,
}

impl Comentario {
    pub fn texto(&self) -> String {
        adf::para_texto(&self.body)
    }
    pub fn menciona(&self, conta: &str) -> bool {
        adf::menciona(&self.body, conta)
    }
    /// Só parte das pessoas do ticket pode ver.
    pub fn restrito(&self) -> bool {
        !self.jsd_public || self.visibility.is_some()
    }
}

/// Grupo ou papel que pode ver o comentário.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Visibilidade {
    #[serde(rename = "type")]
    pub tipo: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identifier: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mencao {
    /// `accountId` da pessoa.
    pub conta: String,
    pub nome: String,
}

#[derive(Debug, Clone, Default)]
pub struct NovoComentario {
    pub texto: String,
    /// Pessoa avisada no começo do comentário.
    pub mencionar: Option<Mencao>,
    pub visibilidade: Option<Visibilidade>,
    pub interno: bool,
}

impl NovoComentario {
    pub(crate) fn corpo(&self) -> Value {
        let mut corpo = adf::de_texto(&self.texto);
        if let Some(m) = &self.mencionar {
            adf::mencionar(&mut corpo, &m.conta, &m.nome);
        }
        let mut v = json!({ "body": corpo });
        if let Some(x) = &self.visibilidade {
            v["visibility"] = json!(x);
        }
        if self.interno {
            v["properties"] = json!([{ "key": "sd.public.comment", "value": { "internal": true } }]);
        }
        v
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PaginaTickets {
    pub issues: Vec<Ticket>,
    pub next_page_token: Option<String>,
}
#[derive(Deserialize)]
pub(crate) struct PaginaComentarios {
    pub comments: Vec<Comentario>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Identidade {
    pub cloud_id: String,
}
#[derive(Deserialize)]
pub(crate) struct Criado {
    pub id: String,
}

fn sim() -> bool {
    true
}

/// "2026-12-23T10:00:00.000-0300" → milissegundos.
fn horario<'de, D: serde::Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
    let s = String::deserialize(d)?;
    DateTime::parse_from_str(&s, "%Y-%m-%dT%H:%M:%S%.f%z")
        .map(|t| t.timestamp_millis())
        .map_err(|_| serde::de::Error::custom(format!("horário inesperado: {s}")))
}
