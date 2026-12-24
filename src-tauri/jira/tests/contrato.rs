//! O contrato com a API, contra respostas de exemplo servidas por um servidor local.
//! Quando o Jira mudar algo, troque o exemplo em `respostas/` e veja aqui o que quebra.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{channel, Receiver};

use jira::{adf, normalizar_site, Cliente, Credencial, Erro, Mencao, NovoComentario, Visibilidade};
use serde_json::{json, Value};

/// Responde uma conexão por item e devolve o que cada pedido trouxe.
fn servidor(respostas: Vec<(u16, &'static str, String)>) -> (Cliente, Receiver<String>) {
    let porta = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", porta.local_addr().unwrap());
    let (envia, recebe) = channel();
    std::thread::spawn(move || {
        for (status, cabecalho, corpo) in respostas {
            let (mut s, _) = porta.accept().unwrap();
            let mut leitor = BufReader::new(s.try_clone().unwrap());
            let (mut pedido, mut tamanho) = (String::new(), 0);
            loop {
                let mut l = String::new();
                leitor.read_line(&mut l).unwrap();
                if let Some(n) = l.to_lowercase().strip_prefix("content-length:") {
                    tamanho = n.trim().parse().unwrap();
                }
                if l.trim().is_empty() {
                    break;
                }
                pedido += &l;
            }
            let mut b = vec![0; tamanho];
            leitor.read_exact(&mut b).unwrap();
            pedido += "\n";
            pedido += &String::from_utf8(b).unwrap();
            write!(s, "HTTP/1.1 {status} X\r\n{cabecalho}Connection: close\r\nContent-Length: {}\r\n\r\n{corpo}", corpo.len()).unwrap();
            let _ = envia.send(pedido);
        }
    });
    let credencial = Credencial { email: "a@b.c".into(), token: "segredo".into() };
    (Cliente::novo(&base, credencial).unwrap(), recebe)
}
fn ok(corpo: &str) -> (u16, &'static str, String) {
    (200, "", corpo.into())
}

#[tokio::test]
async fn usuario_e_autenticacao() {
    let (c, pedidos) = servidor(vec![ok(include_str!("respostas/eu.json"))]);
    let eu = c.eu().await.unwrap();
    assert_eq!((eu.account_id.as_str(), eu.automatico()), ("eu-1", false));
    let p = pedidos.recv().unwrap();
    assert!(p.starts_with("GET /rest/api/3/myself "));
    assert!(p.to_lowercase().contains("authorization: basic "));
}

#[tokio::test]
async fn busca_segue_as_paginas_e_aceita_campos_ausentes() {
    let (c, pedidos) = servidor(vec![ok(include_str!("respostas/busca_1.json")), ok(include_str!("respostas/busca_2.json"))]);
    let t = c.buscar("assignee = currentUser()").await.unwrap();
    assert_eq!(t.iter().map(|t| t.key.as_str()).collect::<Vec<_>>(), ["ABC-1", "ABC-2"]);
    assert_eq!(t[0].fields.assignee.as_ref().unwrap().account_id, "eu-1");
    assert!(!pedidos.recv().unwrap().contains("nextPageToken"));
    assert!(pedidos.recv().unwrap().contains("nextPageToken=pagina-2"));
}

#[tokio::test]
async fn comentarios_em_ordem_com_texto_mencao_e_restricao() {
    let (c, _) = servidor(vec![ok(include_str!("respostas/comentarios.json"))]);
    let v = c.ultimos_comentarios("10001", 50).await.unwrap();
    assert_eq!(v.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["501", "502"]);
    assert!(v[0].author.is_none() && !v[0].restrito());
    assert!(v[1].menciona("eu-1") && !v[1].menciona("ana-1") && v[1].restrito());
    assert_eq!(v[1].texto(), "@Pessoa pode ver isto (https://exemplo.com)?\n\n- um\n- dois\n\n[anexo]\n\nainda aparece");
    assert_eq!(v[1].created, 1_798_032_600_000);
}

#[tokio::test]
async fn comentar_mantem_a_restricao_e_devolve_o_id() {
    let (c, pedidos) = servidor(vec![(201, "", r#"{"id":"900"}"#.into())]);
    let visibilidade = Some(Visibilidade { tipo: "role".into(), value: Some("Developers".into()), identifier: None });
    let novo = NovoComentario { texto: "Oi".into(), visibilidade, interno: true, mencionar: None };
    assert_eq!(c.comentar("10001", &novo).await.unwrap(), "900");
    let p = pedidos.recv().unwrap();
    assert!(p.starts_with("POST /rest/api/3/issue/10001/comment "));
    let corpo: Value = serde_json::from_str(p.lines().last().unwrap()).unwrap();
    assert_eq!(corpo["visibility"], json!({ "type": "role", "value": "Developers" }));
    assert_eq!(corpo["properties"][0]["value"]["internal"], true);
}

#[tokio::test]
async fn escrita_nunca_se_repete_e_diz_quando_ha_duvida() {
    let (c, pedidos) = servidor(vec![(503, "", String::new()), (201, "", r#"{"id":"1"}"#.into())]);
    let novo = NovoComentario { texto: "Oi".into(), ..Default::default() };
    assert!(matches!(c.comentar("1", &novo).await, Err(Erro::Incerto)));
    assert_eq!(pedidos.try_iter().count(), 1);
}

#[tokio::test]
async fn leitura_respeita_a_pausa_curta_e_devolve_a_longa() {
    let (c, _) = servidor(vec![(429, "Retry-After: 1\r\n", String::new()), ok(include_str!("respostas/eu.json"))]);
    assert!(c.eu().await.is_ok());
    let (c, _) = servidor(vec![(429, "Retry-After: 120\r\n", String::new())]);
    assert!(matches!(c.eu().await, Err(Erro::Limite(120))));
}

#[tokio::test]
async fn erros_viram_frases_claras() {
    let (c, _) = servidor(vec![
        (401, "", String::new()),
        (400, "", r#"{"errorMessages":["JQL ruim."],"errors":{"x":"Campo."}}"#.into()),
        ok(r#"{"id":"mudou"}"#),
    ]);
    assert!(matches!(c.eu().await, Err(Erro::Acesso)));
    assert_eq!(c.eu().await.unwrap_err().to_string(), "O Jira respondeu com erro 400. JQL ruim. Campo.");
    let e = c.eu().await.unwrap_err().to_string();
    assert!(e.contains("mudou o formato de usuário") && e.contains("accountId"), "{e}");
}

#[test]
fn texto_vira_adf() {
    let d = adf::de_texto("Oi, Ana.\nVeja https://x.com/a.\n\nObrigado");
    assert_eq!(d["content"].as_array().unwrap().len(), 2);
    let p = &d["content"][0]["content"];
    assert_eq!(p[1]["type"], "hardBreak");
    assert_eq!((p[3]["text"].as_str(), p[4]["text"].as_str()), (Some("https://x.com/a"), Some(".")));
    assert_eq!(adf::para_texto(&d), "Oi, Ana.\nVeja https://x.com/a.\n\nObrigado");
}

#[test]
fn so_aceita_sites_da_atlassian() {
    for s in ["empresa", "https://Empresa.atlassian.net/browse/X-1", " empresa.atlassian.net "] {
        assert_eq!(normalizar_site(s).unwrap(), "empresa.atlassian.net");
    }
    for s in ["", "outro.com", "a.atlassian.net.mal.com", "x@y"] {
        assert!(normalizar_site(s).is_err(), "{s}");
    }
}

#[test]
fn mencao_abre_o_comentario_sem_mexer_no_texto() {
    let mut doc = adf::de_texto("Pode ir.\n\nVeja https://x.com");
    let antes = doc["content"][1].clone();
    let m = Mencao { conta: "712:ab".into(), nome: "Ana Lima".into() };
    adf::mencionar(&mut doc, &m.conta, &m.nome);
    assert_eq!(doc["content"][0]["content"][0]["attrs"]["id"], "712:ab");
    assert_eq!(doc["content"][1], antes);
    assert!(adf::menciona(&doc, "712:ab"));
    assert!(adf::para_texto(&doc).starts_with("@Ana Lima Pode ir."));
}
