//! Atlassian Document Format, o formato dos textos do Jira, de e para texto simples.

use serde_json::{json, Value};

fn filhos(n: &Value) -> &[Value] {
    n["content"].as_array().map_or(&[], Vec::as_slice)
}

pub fn menciona(n: &Value, conta: &str) -> bool {
    (n["type"] == "mention" && n["attrs"]["id"] == conta) || filhos(n).iter().any(|f| menciona(f, conta))
}

pub fn para_texto(doc: &Value) -> String {
    // Alguns campos antigos ainda chegam como texto puro
    if let Some(s) = doc.as_str() {
        return s.trim().into();
    }
    blocos(filhos(doc), "\n\n").trim().into()
}

fn blocos(nos: &[Value], entre: &str) -> String {
    nos.iter().map(bloco).filter(|s| !s.trim().is_empty()).collect::<Vec<_>>().join(entre)
}

fn bloco(n: &Value) -> String {
    let itens = |marca: &dyn Fn(usize) -> String| {
        filhos(n)
            .iter()
            .enumerate()
            .map(|(i, f)| format!("{}{}", marca(i), blocos(filhos(f), "\n").replace('\n', "\n  ")))
            .collect::<Vec<_>>()
            .join("\n")
    };
    match n["type"].as_str().unwrap_or_default() {
        "paragraph" | "heading" | "codeBlock" | "caption" => filhos(n).iter().map(linha).collect(),
        "bulletList" => itens(&|_| "- ".into()),
        "orderedList" => {
            let inicio = n["attrs"]["order"].as_u64().unwrap_or(1) as usize;
            itens(&|i| format!("{}. ", i + inicio))
        }
        "taskList" | "decisionList" => filhos(n)
            .iter()
            .map(|t| {
                let feito = if t["attrs"]["state"] == "DONE" { "[x] " } else { "[ ] " };
                format!("{feito}{}", filhos(t).iter().map(linha).collect::<String>())
            })
            .collect::<Vec<_>>()
            .join("\n"),
        "blockquote" => format!("> {}", blocos(filhos(n), "\n").replace('\n', "\n> ")),
        "tableRow" => blocos(filhos(n), " | "),
        "table" | "tableCell" | "tableHeader" => blocos(filhos(n), "\n"),
        "mediaSingle" | "mediaGroup" | "media" => "[anexo]".into(),
        "rule" => String::new(),
        // Bloco desconhecido: mostra o que houver dentro em vez de sumir com ele
        _ if !filhos(n).is_empty() => blocos(filhos(n), "\n"),
        _ => linha(n),
    }
}

fn linha(n: &Value) -> String {
    let a = &n["attrs"];
    let s = |v: &Value| v.as_str().unwrap_or_default().to_string();
    match n["type"].as_str().unwrap_or_default() {
        "text" => {
            let texto = s(&n["text"]);
            let link = n["marks"].as_array().and_then(|m| m.iter().find(|m| m["type"] == "link"));
            match link.and_then(|l| l["attrs"]["href"].as_str()) {
                Some(url) if url != texto => format!("{texto} ({url})"),
                _ => texto,
            }
        }
        "hardBreak" => "\n".into(),
        "mention" => {
            let nome = s(&a["text"]);
            if nome.starts_with('@') { nome } else { format!("@{nome}") }
        }
        "emoji" => a["text"].as_str().map_or_else(|| s(&a["shortName"]), Into::into),
        "inlineCard" | "blockCard" | "embedCard" => s(&a["url"]),
        "status" => s(&a["text"]),
        "mediaInline" => "[anexo]".into(),
        _ => s(&n["text"]) + &filhos(n).iter().map(linha).collect::<String>(),
    }
}

/// Linha em branco separa parágrafos. Endereços viram links.
pub fn de_texto(texto: &str) -> Value {
    let texto = texto.trim().replace("\r\n", "\n");
    let paragrafos: Vec<Value> = texto
        .split("\n\n")
        .map(|p| p.trim_matches('\n'))
        .filter(|p| !p.trim().is_empty())
        .map(|p| {
            let mut nos = vec![];
            for (i, l) in p.lines().enumerate() {
                if i > 0 {
                    nos.push(json!({ "type": "hardBreak" }));
                }
                com_links(l, &mut nos);
            }
            json!({ "type": "paragraph", "content": nos })
        })
        .collect();
    json!({ "type": "doc", "version": 1, "content": paragrafos })
}

/// Põe a menção no começo do primeiro parágrafo.
pub fn mencionar(doc: &mut Value, conta: &str, nome: &str) {
    let mencao = json!({ "type": "mention", "attrs": { "id": conta, "text": format!("@{nome}") } });
    if let Some(nos) = doc["content"][0]["content"].as_array_mut() {
        nos.splice(0..0, [mencao, json!({ "type": "text", "text": " " })]);
    }
}

fn com_links(l: &str, nos: &mut Vec<Value>) {
    let mut simples = String::new();
    // A API recusa nó de texto vazio
    let soltar = |s: &mut String, nos: &mut Vec<Value>| {
        if !s.is_empty() {
            nos.push(json!({ "type": "text", "text": std::mem::take(s) }));
        }
    };
    for parte in l.split_inclusive(' ') {
        let Some(inicio) = parte.find("https://").or_else(|| parte.find("http://")) else {
            simples.push_str(parte);
            continue;
        };
        let url = parte[inicio..].trim_end_matches([' ', '.', ',', ';', ':', '!', '?', ')', ']', '"', '\'']);
        simples.push_str(&parte[..inicio]);
        soltar(&mut simples, nos);
        nos.push(json!({ "type": "text", "text": url, "marks": [{ "type": "link", "attrs": { "href": url } }] }));
        simples.push_str(&parte[inicio + url.len()..]);
    }
    soltar(&mut simples, nos);
}
