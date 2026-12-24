use std::time::Duration;

use reqwest::{header, RequestBuilder, Response, StatusCode};
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::rotas;
use crate::tipos::{Criado, Identidade, NovoComentario, PaginaComentarios, PaginaTickets, CAMPOS};
use crate::{Comentario, Erro, Resultado, Ticket, Usuario};

const PRAZO: Duration = Duration::from_secs(20);
const TENTATIVAS: u32 = 3;
/// Acima disso não vale segurar a sincronização: devolve `Erro::Limite`.
const ESPERA_MAXIMA: u64 = 10;
const PAGINAS: usize = 10;

#[derive(Clone)]
pub struct Credencial {
    pub email: String,
    pub token: String,
}

pub struct Cliente {
    http: reqwest::Client,
    base: String,
    credencial: Credencial,
}

/// "https://empresa.atlassian.net/browse/X" ou "empresa" → "empresa.atlassian.net".
/// Só aceita sites da Atlassian, para o token nunca ir a outro lugar.
pub fn normalizar_site(texto: &str) -> Resultado<String> {
    let s = texto.trim().to_lowercase();
    let s = s.strip_prefix("https://").unwrap_or(&s).split('/').next().unwrap_or_default();
    let nome = s.strip_suffix(".atlassian.net").unwrap_or(s);
    if nome.is_empty() || !nome.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(Erro::Site(texto.trim().into()));
    }
    Ok(format!("{nome}.atlassian.net"))
}

impl Cliente {
    /// Para uma `base` já descoberta por `conectar`.
    pub fn novo(base: &str, credencial: Credencial) -> Resultado<Self> {
        let http = reqwest::Client::builder()
            .timeout(PRAZO)
            // Um desvio nunca leva a credencial a outro endereço
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("pilha")
            .build()
            .map_err(|_| Erro::Rede)?;
        Ok(Self { http, base: base.trim_end_matches('/').into(), credencial })
    }

    /// Confere a credencial e descobre o endereço certo para o tipo de token.
    pub async fn conectar(site: &str, credencial: Credencial) -> Resultado<(Self, Usuario)> {
        let site = normalizar_site(site)?;
        let mut c = Self::novo(&rotas::base_direta(&site), credencial)?;
        match c.eu().await {
            Err(Erro::Acesso) => {}
            outro => return outro.map(|eu| (c, eu)),
        }
        // Sem credencial: este endereço é público
        let r = c.http.get(rotas::identidade(&site)).send().await.map_err(|_| Erro::Rede)?;
        c.base = rotas::base_com_escopos(&ler::<Identidade>(r, "identidade do site").await?.cloud_id);
        let eu = c.eu().await?;
        Ok((c, eu))
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    pub async fn eu(&self) -> Resultado<Usuario> {
        self.obter(rotas::EU, &[], "usuário").await
    }

    /// Todos os tickets da busca, até o limite de páginas.
    pub async fn buscar(&self, jql: &str) -> Resultado<Vec<Ticket>> {
        let mut todos = vec![];
        let mut proxima: Option<String> = None;
        for _ in 0..PAGINAS {
            let mut p = vec![("jql", jql), ("fields", CAMPOS), ("maxResults", "100")];
            if let Some(t) = &proxima {
                p.push(("nextPageToken", t));
            }
            let pagina: PaginaTickets = self.obter(rotas::BUSCA, &p, "busca").await?;
            todos.extend(pagina.issues);
            proxima = pagina.next_page_token;
            if proxima.is_none() {
                break;
            }
        }
        Ok(todos)
    }

    /// Os últimos comentários, do mais antigo para o mais novo.
    pub async fn ultimos_comentarios(&self, ticket: &str, quantos: usize) -> Resultado<Vec<Comentario>> {
        let quantos = quantos.to_string();
        let p = [("orderBy", "-created"), ("maxResults", quantos.as_str())];
        let mut pagina: PaginaComentarios = self.obter(&rotas::comentarios(ticket), &p, "comentários").await?;
        pagina.comments.reverse();
        Ok(pagina.comments)
    }

    /// Publica e devolve o id. Nunca repete sozinho: um comentário duplicado é pior que um erro.
    pub async fn comentar(&self, ticket: &str, novo: &NovoComentario) -> Resultado<String> {
        let pedido = self
            .http
            .post(format!("{}{}", self.base, rotas::comentarios(ticket)))
            .header(header::CONTENT_TYPE, "application/json")
            .body(novo.corpo().to_string());
        let r = self.assinar(pedido).send().await.map_err(|e| if e.is_connect() { Erro::Rede } else { Erro::Incerto })?;
        if r.status().is_server_error() {
            return Err(Erro::Incerto);
        }
        match ler::<Criado>(r, "comentário criado").await {
            // Foi aceito: um problema ao ler a confirmação não quer dizer que falhou
            Err(Erro::Formato { .. } | Erro::Rede) => Err(Erro::Incerto),
            outro => outro.map(|c| c.id),
        }
    }

    fn assinar(&self, r: RequestBuilder) -> RequestBuilder {
        r.basic_auth(&self.credencial.email, Some(&self.credencial.token)).header(header::ACCEPT, "application/json")
    }

    /// Leitura, repetida em caso de limite de uso ou falha passageira.
    async fn obter<T: DeserializeOwned>(&self, rota: &str, params: &[(&str, &str)], onde: &str) -> Resultado<T> {
        let mut tentativa = 1;
        loop {
            let r = self.assinar(self.http.get(format!("{}{rota}", self.base)).query(params)).send().await;
            let espera = match &r {
                Ok(r) if passageiro(r.status()) => pausa(r).unwrap_or(u64::from(tentativa)),
                Ok(_) => 0,
                Err(_) => u64::from(tentativa),
            };
            if espera == 0 || tentativa == TENTATIVAS || espera > ESPERA_MAXIMA {
                return ler(r.map_err(|_| Erro::Rede)?, onde).await;
            }
            tokio::time::sleep(Duration::from_secs(espera)).await;
            tentativa += 1;
        }
    }
}

fn passageiro(s: StatusCode) -> bool {
    s == StatusCode::TOO_MANY_REQUESTS || matches!(s.as_u16(), 502..=504)
}

fn pausa(r: &Response) -> Option<u64> {
    r.headers().get(header::RETRY_AFTER)?.to_str().ok()?.parse().ok().map(|s: u64| s.max(1))
}

async fn ler<T: DeserializeOwned>(r: Response, onde: &str) -> Resultado<T> {
    let (status, espera) = (r.status(), pausa(&r));
    let corpo = r.text().await.map_err(|_| Erro::Rede)?;
    match status.as_u16() {
        200..=299 => {
            serde_json::from_str(&corpo).map_err(|e| Erro::Formato { onde: onde.into(), motivo: e.to_string() })
        }
        401 | 403 => Err(Erro::Acesso),
        404 => Err(Erro::NaoEncontrado),
        429 => Err(Erro::Limite(espera.unwrap_or(60))),
        s => Err(Erro::Recusado { status: s, motivo: motivo(&corpo) }),
    }
}

/// Junta `errorMessages` e `errors`, o formato de erro do Jira.
fn motivo(corpo: &str) -> String {
    let v: Value = serde_json::from_str(corpo).unwrap_or_default();
    let lista = v["errorMessages"].as_array().into_iter().flatten().filter_map(Value::as_str);
    let campos = v["errors"].as_object().into_iter().flat_map(|o| o.values()).filter_map(Value::as_str);
    lista.chain(campos).collect::<Vec<_>>().join(" ")
}
