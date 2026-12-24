//! Plano B sem modelo: corrige o básico do texto e procura palavras.

use super::{PedidoRegra, RegraLida};

const ABREVIACOES: &[(&str, &str)] = &[
    ("pq", "porque"), ("vc", "você"), ("vcs", "vocês"), ("tb", "também"), ("tbm", "também"),
    ("q", "que"), ("hj", "hoje"), ("amanha", "amanhã"), ("nao", "não"), ("n", "não"),
    ("msg", "mensagem"), ("obg", "obrigado"), ("pf", "por favor"), ("pfv", "por favor"), ("blz", "beleza"),
];

pub fn ajustar(texto: &str) -> String {
    let mut saida = String::with_capacity(texto.len() + 8);
    let mut palavra = String::new();
    // O espaço final descarrega a última palavra
    for c in texto.trim().chars().chain([' ']) {
        if c.is_alphabetic() {
            palavra.push(c);
            continue;
        }
        let minuscula = palavra.to_lowercase();
        match ABREVIACOES.iter().find(|(de, _)| *de == minuscula) {
            Some((_, para)) => saida.push_str(para),
            None => saida.push_str(&palavra),
        }
        palavra.clear();
        if !(c == ' ' && saida.ends_with(' ')) {
            saida.push(c);
        }
    }
    let saida = saida.trim_end();
    let mut letras = saida.chars();
    let Some(primeira) = letras.next() else { return String::new() };
    let mut pronto: String = primeira.to_uppercase().chain(letras).collect();
    if !pronto.ends_with(['.', '!', '?', '…', ')', ':']) {
        pronto.push('.');
    }
    pronto
}

fn raiz(palavra: &str) -> String {
    let p: String = palavra
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ô' | 'õ' => 'o',
            'ú' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect();
    p.strip_suffix('s').map(Into::into).unwrap_or(p)
}

pub fn interpretar(p: &PedidoRegra) -> RegraLida {
    const VAZIAS: &[&str] = &["tambem", "mensagen", "pergunta", "esconde", "remove", "quando"];
    const TIRAR: &[&str] = &["tira", "tirar", "remove", "esconde", "oculta", "sem", "nao"];
    let palavras: Vec<String> = p.pedido.split(|c: char| !c.is_alphanumeric() && c != '-').map(raiz).collect();
    let tirar = palavras.iter().any(|w| TIRAR.contains(&w.as_str()));
    let busca: Vec<&String> = palavras.iter().filter(|w| w.chars().count() > 4 && !VAZIAS.contains(&w.as_str())).collect();
    let achadas: Vec<i64> = p
        .conversas
        .iter()
        .filter(|c| {
            let texto = raiz(&format!("{} {} {}", c.origem, c.quem, c.texto));
            busca.iter().any(|w| texto.contains(w.as_str()))
        })
        .map(|c| c.id)
        .collect();
    let (entram, saem) = if tirar { (vec![], achadas) } else { (achadas, vec![]) };
    RegraLida {
        nome: p.pedido.chars().take(70).collect(),
        instrucao: p.pedido.clone(),
        entram,
        saem,
        ..Default::default()
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::ia::ConversaCurta;

    #[test]
    fn expande_abreviacao_e_fecha_a_frase() {
        assert_eq!(ajustar("  pode ir, pq  hj dá "), "Pode ir, porque hoje dá.");
        assert_eq!(ajustar("vc viu?"), "Você viu?");
        assert_eq!(ajustar("   "), "");
    }

    #[test]
    fn regra_simples_acha_por_palavra_e_entende_tirar() {
        let conversas = vec![
            ConversaCurta { id: 1, origem: "slack, #site".into(), quem: "Ana".into(), texto: "Quem testa o formulário?".into() },
            ConversaCurta { id: 2, origem: "slack, #geral".into(), quem: "Bia".into(), texto: "Café às 16h".into() },
        ];
        let p = |pedido: &str| PedidoRegra { pedido: pedido.into(), hoje: String::new(), conversas: conversas.clone() };
        assert_eq!(interpretar(&p("traz as perguntas dos formularios")).entram, [1]);
        assert_eq!(interpretar(&p("esconde o que for formulário")).saem, [1]);
    }
}
