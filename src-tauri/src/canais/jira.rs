//! Adaptador entre o SDK do Jira (`jira/`) e o contrato de canal. Aqui ficam as escolhas da Pilha:
//! quais tickets olhar, o que conta como mensagem nova e por que ela chegou até você.

use ::jira::{Cliente, Comentario, Credencial, Mencao, NovoComentario, Ticket};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use super::{Canal, Lote, Pessoa, Recebida, CONTA_APAGADA};
use crate::dominio::{agora_ms, Motivo};
use crate::erro::{Erro, Resultado};

const MINUTO: i64 = 60_000;
/// Primeira leitura, e o máximo que se volta atrás depois de muito tempo sem abrir o app.
const JANELA: i64 = 7 * 24 * 60 * MINUTO;
/// O Jira demora um pouco para indexar: cada busca repete os últimos minutos. O banco ignora repetidas.
const FOLGA: i64 = 5 * MINUTO;
/// Comentários lidos por ticket: os novos e o contexto para o resumo.
const COMENTARIOS: usize = 50;

/// Guardada no banco, sem o token.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Config {
    pub email: String,
    pub base: String,
    pub eu: String,
}

pub struct Jira {
    cliente: Cliente,
    site: String,
    eu: String,
}

impl From<::jira::Erro> for Erro {
    fn from(e: ::jira::Erro) -> Self {
        Erro::Canal(e.to_string())
    }
}

/// Confere a credencial no site. Devolve o nome da conta e a configuração a guardar.
pub async fn conectar(site: &str, email: &str, token: &str) -> Resultado<(String, Config)> {
    let site = ::jira::normalizar_site(site)?;
    let credencial = Credencial { email: email.into(), token: token.into() };
    let (cliente, eu) =
        Cliente::conectar(&site, credencial).await.map_err(|e| Erro::Canal(format!("{site}: {e}")))?;
    Ok((site, Config { email: email.into(), base: cliente.base().into(), eu: eu.account_id }))
}

impl Jira {
    pub fn novo(site: &str, config: Config, token: String) -> Resultado<Self> {
        let cliente = Cliente::novo(&config.base, Credencial { email: config.email, token })?;
        Ok(Self { cliente, site: site.into(), eu: config.eu })
    }
}

#[async_trait]
impl Canal for Jira {
    async fn buscar(&self, cursor: Option<&str>) -> Resultado<Lote> {
        let agora = agora_ms();
        let lido: Option<i64> = cursor.and_then(|c| c.parse().ok());
        let desde = lido.map_or(0, |l| l - FOLGA).max(agora - JANELA);
        let (mut mensagens, mut etiquetas) = (vec![], vec![]);
        for t in self.cliente.buscar(&jql(desde, agora)).await? {
            let comentarios = self.cliente.ultimos_comentarios(&t.id, COMENTARIOS).await?;
            mensagens.extend(traduzir(&self.site, &self.eu, &t, &comentarios, desde, lido.is_none()));
            etiquetas.push((t.id, t.fields.labels));
        }
        Ok(Lote { mensagens, etiquetas, cursor: Some(agora.to_string()) })
    }

    async fn responder(&self, ticket: &str, texto: &str, mencionar: Option<&Pessoa>) -> Resultado<String> {
        let comentarios = self.cliente.ultimos_comentarios(ticket, COMENTARIOS).await?;
        let mencionar = mencionar.map(|p| Mencao { conta: p.externo_id.clone(), nome: p.nome.clone() });
        let novo = NovoComentario { mencionar, ..resposta(&self.eu, &comentarios, texto) };
        Ok(self.cliente.comentar(ticket, &novo).await?)
    }
}

/// Tempo relativo: não depende do fuso configurado no Jira.
fn jql(desde: i64, agora: i64) -> String {
    let minutos = (agora - desde) / MINUTO + 1;
    format!(
        "(assignee = currentUser() OR reporter = currentUser() OR watcher = currentUser() OR comment ~ currentUser()) \
         AND updated >= -{minutos}m ORDER BY updated ASC"
    )
}

fn minha(c: &Comentario, eu: &str) -> bool {
    c.author.as_ref().is_some_and(|a| a.account_id == eu)
}

/// Um ticket vira uma conversa. Vazio se nada aconteceu nele desde a última leitura.
fn traduzir(site: &str, eu: &str, t: &Ticket, comentarios: &[Comentario], desde: i64, primeira: bool) -> Vec<Recebida> {
    let houve_novo = comentarios.iter().any(|c| c.created >= desde);
    // Na primeira leitura, o que você já respondeu não interessa
    let respondido = comentarios.last().is_none_or(|c| minha(c, eu));
    if !houve_novo || (primeira && respondido) {
        return vec![];
    }
    let sou = |u: &Option<::jira::Usuario>| u.as_ref().is_some_and(|u| u.account_id == eu);
    let meu_ticket = sou(&t.fields.assignee) || sou(&t.fields.reporter);
    let mut ja_falei = false;
    let mut saida = vec![];
    for c in comentarios {
        let minha = minha(c, eu);
        let motivo = if minha {
            Motivo::Outro
        } else if c.author.as_ref().is_some_and(|a| a.automatico()) {
            Motivo::Automatico
        } else if c.menciona(eu) {
            Motivo::Mencao
        } else if ja_falei {
            Motivo::Resposta
        } else if meu_ticket {
            Motivo::Ticket
        } else {
            Motivo::Outro
        };
        ja_falei |= minha;
        let texto = c.texto();
        saida.push(Recebida {
            conversa_externa: t.id.clone(),
            lugar: t.key.clone(),
            titulo: t.fields.summary.clone(),
            url: Some(format!("https://{site}/browse/{}", t.key)),
            externo_id: c.id.clone(),
            autor_externo: c.author.as_ref().map_or(CONTA_APAGADA.into(), |a| a.account_id.clone()),
            autor: match &c.author {
                _ if minha => "Você".into(),
                Some(a) if !a.display_name.is_empty() => a.display_name.clone(),
                _ => "Conta apagada".into(),
            },
            minha,
            motivo,
            texto: if texto.is_empty() { "[sem texto]".into() } else { texto },
            criada_em: c.created,
        });
    }
    saida
}

/// Quem respondeu a um comentário restrito não quer publicá-lo para todos: a restrição é mantida.
fn resposta(eu: &str, comentarios: &[Comentario], texto: &str) -> NovoComentario {
    let restrito = comentarios.iter().rev().take_while(|c| !minha(c, eu)).find(|c| c.restrito());
    NovoComentario {
        texto: texto.into(),
        mencionar: None,
        visibilidade: restrito.and_then(|c| c.visibility.clone()),
        interno: restrito.is_some_and(|c| !c.jsd_public),
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

    fn ticket(responsavel: &str, etiqueta: &str) -> Ticket {
        serde_json::from_value(json!({ "id": "1", "key": "ABC-1", "fields": {
            "summary": "Título", "labels": [etiqueta], "assignee": { "accountId": responsavel } } }))
        .unwrap()
    }
    fn fala(id: &str, quem: &str, tipo: &str, menciona: bool, minuto: i64) -> Comentario {
        let no = if menciona { json!({ "type": "mention", "attrs": { "id": "eu", "text": "@Eu" } }) } else { json!({ "type": "text", "text": "oi" }) };
        serde_json::from_value(json!({ "id": id, "author": { "accountId": quem, "displayName": quem, "accountType": tipo },
            "created": format!("2026-01-01T10:{minuto:02}:00.000+0000"),
            "body": { "type": "doc", "content": [{ "type": "paragraph", "content": [no] }] } }))
        .unwrap()
    }
    fn motivos(t: &Ticket, c: &[Comentario]) -> Vec<Motivo> {
        traduzir("x.atlassian.net", "eu", t, c, 0, false).iter().map(|r| r.motivo).collect()
    }

    #[test]
    fn motivo_de_cada_comentario() {
        let c = [
            fala("1", "ana", "atlassian", false, 1),
            fala("2", "robo", "app", true, 2),
            fala("3", "eu", "atlassian", false, 3),
            fala("4", "ana", "atlassian", false, 4),
            fala("5", "ana", "atlassian", true, 5),
        ];
        use Motivo::*;
        assert_eq!(motivos(&ticket("eu", ""), &c), [Ticket, Automatico, Outro, Resposta, Mencao]);
        assert_eq!(motivos(&ticket("ana", ""), &c[..1]), [Outro]);
    }

    #[test]
    fn so_traz_ticket_com_comentario_novo() {
        let (t, c) = (ticket("eu", ""), [fala("1", "ana", "atlassian", false, 1), fala("2", "eu", "atlassian", false, 2)]);
        let ler = |c: &[Comentario], desde, primeira| traduzir("x.atlassian.net", "eu", &t, c, desde, primeira).len();
        assert_eq!(ler(&c, c[1].created + 1, false), 0);
        assert_eq!(ler(&c, 0, true), 0, "já respondido na primeira leitura");
        assert_eq!(ler(&c, 0, false), 2, "respondi por fora: precisa sair da pilha");
        assert_eq!(ler(&c[..1], 0, true), 1);
        assert_eq!(ler(&[], 0, false), 0);
        assert_eq!(traduzir("x.atlassian.net", "eu", &t, &c, 0, false)[0].url.as_deref(), Some("https://x.atlassian.net/browse/ABC-1"));
    }

    #[test]
    fn resposta_mantem_a_restricao_do_que_esta_pendente() {
        let mut c = vec![fala("1", "ana", "atlassian", false, 1), fala("2", "eu", "atlassian", false, 2), fala("3", "ana", "atlassian", false, 3)];
        c[0].jsd_public = false;
        let r = resposta("eu", &c, "ok");
        assert!(!r.interno && r.visibilidade.is_none(), "a restrição antiga já foi respondida");
        c[2].jsd_public = false;
        assert!(resposta("eu", &c, "ok").interno);
    }

    #[test]
    fn busca_por_tempo_relativo() {
        assert!(jql(0, 10 * MINUTO).contains("updated >= -11m"));
    }
}
