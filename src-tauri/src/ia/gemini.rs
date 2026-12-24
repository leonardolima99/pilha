//! Gemini, pela API REST. Referência: https://ai.google.dev/api/generate-content

use std::time::Duration;

use reqwest::{redirect, Client, StatusCode};
use schemars::generate::SchemaSettings;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

use super::Uso;
use crate::erro::{Erro, Resultado};

const BASE: &str = "https://generativelanguage.googleapis.com/v1beta/models";

pub struct Gemini {
    cliente: Client,
    chave: String,
    modelo: String,
    base: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Resposta {
    #[serde(default)]
    candidates: Vec<Candidato>,
    #[serde(default)]
    usage_metadata: Consumo,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Candidato {
    #[serde(default)]
    content: Conteudo,
    #[serde(default)]
    finish_reason: String,
}

#[derive(Default, Deserialize)]
struct Conteudo {
    #[serde(default)]
    parts: Vec<Parte>,
}

#[derive(Deserialize)]
struct Parte {
    #[serde(default)]
    text: String,
    /// Raciocínio do modelo, não faz parte da resposta.
    #[serde(default)]
    thought: bool,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Consumo {
    prompt_token_count: i64,
    candidates_token_count: i64,
    thoughts_token_count: i64,
}

impl Gemini {
    pub fn novo(chave: &str, modelo: &str) -> Resultado<Self> {
        let cliente = Client::builder()
            .timeout(Duration::from_secs(60))
            // A chave vai num cabeçalho: não pode seguir para outro endereço
            .redirect(redirect::Policy::none())
            .build()
            .map_err(|e| Erro::Ia(format!("Não deu para preparar o modelo: {e}")))?;
        Ok(Self { cliente, chave: chave.into(), modelo: modelo.into(), base: BASE.into() })
    }

    pub async fn pedir_texto(&self, sistema: &str, texto: String) -> Resultado<(String, Uso)> {
        self.pedir(sistema, texto, json!({})).await
    }

    pub async fn pedir_dados<T: JsonSchema>(&self, sistema: &str, texto: String) -> Resultado<(String, Uso)> {
        let formato = json!({ "responseMimeType": "application/json", "responseJsonSchema": esquema::<T>() });
        self.pedir(sistema, texto, formato).await
    }

    async fn pedir(&self, sistema: &str, texto: String, mut config: Value) -> Resultado<(String, Uso)> {
        config["maxOutputTokens"] = json!(8000);
        // A linha 2.x recusa este campo
        if !self.modelo.starts_with("gemini-2") {
            config["thinkingConfig"] = json!({ "thinkingLevel": "low" });
        }
        let corpo = json!({
            "systemInstruction": { "parts": [{ "text": sistema }] },
            "contents": [{ "role": "user", "parts": [{ "text": texto }] }],
            "generationConfig": config,
        });
        let r = self
            .cliente
            .post(format!("{}/{}:generateContent", self.base, self.modelo))
            .header("x-goog-api-key", &self.chave)
            .json(&corpo)
            .send()
            .await
            .map_err(falha_de_rede)?;
        let status = r.status();
        if !status.is_success() {
            let corpo: Value = r.json().await.unwrap_or_default();
            eprintln!("gemini {status}: {}", corpo["error"]["message"].as_str().unwrap_or("sem detalhe"));
            return Err(Erro::Ia(traduzir(status, &corpo)));
        }
        let r: Resposta = r.json().await.map_err(falha_de_rede)?;
        let uso = Uso {
            entrada: r.usage_metadata.prompt_token_count,
            saida: r.usage_metadata.candidates_token_count + r.usage_metadata.thoughts_token_count,
        };
        let recusou = || Erro::IaConversa("O modelo recusou esta mensagem.".into(), uso);
        // Pedido bloqueado volta sem nenhum candidato
        let c = r.candidates.into_iter().next().ok_or_else(recusou)?;
        match c.finish_reason.as_str() {
            "STOP" => {}
            "MAX_TOKENS" => return Err(Erro::IaConversa("O modelo não terminou a resposta.".into(), uso)),
            _ => return Err(recusou()),
        }
        Ok((c.content.parts.into_iter().filter(|p| !p.thought).map(|p| p.text).collect(), uso))
    }
}

/// Esquema sem referências e sem formatos numéricos do Rust, que a API não documenta.
fn esquema<T: JsonSchema>() -> Value {
    fn limpar(v: &mut Value) {
        match v {
            Value::Object(o) => {
                if o.get("format").is_some_and(|f| f == "int64") {
                    o.remove("format");
                }
                o.values_mut().for_each(limpar);
            }
            Value::Array(a) => a.iter_mut().for_each(limpar),
            _ => {}
        }
    }
    let gerador = SchemaSettings::draft2020_12().with(|s| {
        s.inline_subschemas = true;
        s.meta_schema = None;
    });
    let mut v = gerador.into_generator().into_root_schema_for::<T>().to_value();
    limpar(&mut v);
    v
}

fn traduzir(status: StatusCode, corpo: &Value) -> String {
    // Chave errada volta como 400, só o motivo diz o que foi
    let chave_errada = corpo["error"]["details"]
        .as_array()
        .is_some_and(|d| d.iter().any(|x| x["reason"] == "API_KEY_INVALID"));
    match status.as_u16() {
        _ if chave_errada => "A chave do modelo não foi aceita.".into(),
        401 | 403 => "A chave do modelo não foi aceita.".into(),
        404 => "Este modelo não existe ou não está liberado para a sua chave.".into(),
        429 => "O limite de uso do modelo foi atingido agora.".into(),
        500.. => "O modelo está fora do ar agora.".into(),
        n => format!("O modelo devolveu um erro ({n}): {}", corpo["error"]["message"].as_str().unwrap_or("sem detalhe")),
    }
}

fn falha_de_rede(e: reqwest::Error) -> Erro {
    Erro::Ia(if e.is_timeout() {
        "O modelo demorou demais.".into()
    } else if e.is_decode() {
        "O modelo respondeu algo que a Pilha não entendeu.".into()
    } else {
        "Sem conexão com o modelo.".into()
    })
}

#[cfg(test)]
mod testes {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread::JoinHandle;

    use super::*;
    use crate::ia::{RegraLida, Resumo};

    /// Servidor de uma resposta só. Devolve o pedido recebido.
    fn servidor(status: &'static str, corpo: Value) -> (Gemini, JoinHandle<String>) {
        let porta = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut g = Gemini::novo("chave", "gemini-3.5-flash-lite").unwrap();
        g.base = format!("http://{}", porta.local_addr().unwrap());
        let fio = std::thread::spawn(move || {
            let (mut c, _) = porta.accept().unwrap();
            let (mut pedido, mut parte) = (String::new(), [0; 8192]);
            loop {
                let n = c.read(&mut parte).unwrap();
                pedido.push_str(&String::from_utf8_lossy(&parte[..n]));
                let Some((topo, resto)) = pedido.split_once("\r\n\r\n") else { continue };
                let tamanho = topo.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length: ")?.parse().ok());
                if n == 0 || resto.len() >= tamanho.unwrap_or(0) {
                    break;
                }
            }
            let corpo = corpo.to_string();
            write!(c, "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{corpo}", corpo.len()).unwrap();
            pedido
        });
        (g, fio)
    }

    #[tokio::test]
    async fn pede_no_formato_e_ignora_o_raciocinio() {
        let (g, fio) = servidor("200 OK", json!({
            "candidates": [{ "finishReason": "STOP", "content": { "parts": [
                { "text": "pensando", "thought": true }, { "text": "{\"a\":" }, { "text": "1}" }] } }],
            "usageMetadata": { "promptTokenCount": 10, "candidatesTokenCount": 3, "thoughtsTokenCount": 2 }
        }));
        let (texto, uso) = g.pedir_dados::<Resumo>("sistema", "oi".into()).await.unwrap();
        assert_eq!((texto.as_str(), uso.entrada, uso.saida), ("{\"a\":1}", 10, 5));
        let pedido = fio.join().unwrap();
        assert!(pedido.starts_with("POST /gemini-3.5-flash-lite:generateContent "));
        assert!(pedido.contains("x-goog-api-key: chave"));
        let corpo: Value = serde_json::from_str(pedido.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(corpo["systemInstruction"]["parts"][0]["text"], "sistema");
        assert_eq!(corpo["generationConfig"]["responseMimeType"], "application/json");
        assert!(corpo["generationConfig"]["responseJsonSchema"]["properties"]["regras"]["items"]["properties"]["id"].is_object());
    }

    #[tokio::test]
    async fn erros_viram_frases_e_recusa_vale_so_para_a_conversa() {
        let chave = json!({ "error": { "code": 400, "details": [{ "reason": "API_KEY_INVALID" }] } });
        let (g, _f) = servidor("400 Bad Request", chave);
        assert_eq!(g.pedir_texto("s", "oi".into()).await.unwrap_err().to_string(), "A chave do modelo não foi aceita.");
        let (g, _f) = servidor("200 OK", json!({ "promptFeedback": { "blockReason": "SAFETY" } }));
        assert!(matches!(g.pedir_texto("s", "oi".into()).await, Err(Erro::IaConversa(..))));
        let (g, _f) = servidor("429 Too Many Requests", json!({}));
        assert!(matches!(g.pedir_texto("s", "oi".into()).await, Err(Erro::Ia(_))));
    }

    #[test]
    fn esquema_sem_referencias() {
        let s = format!("{}{}", esquema::<Resumo>(), esquema::<RegraLida>());
        assert!(!s.contains("$ref") && !s.contains("$defs") && !s.contains("$schema") && !s.contains("int64"), "{s}");
    }
}
