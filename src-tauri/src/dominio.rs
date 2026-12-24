//! Tipos centrais e a regra que decide o que entra na pilha. Sem banco, rede ou janela.

use serde::{Deserialize, Serialize};

/// Enum guardado como texto no banco e enviado como o mesmo texto à interface.
macro_rules! enum_texto {
    ($(#[$m:meta])* $nome:ident { $($var:ident = $txt:literal),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum $nome { $(#[serde(rename = $txt)] $var),+ }

        impl $nome {
            pub fn texto(self) -> &'static str { match self { $(Self::$var => $txt),+ } }
        }
        impl rusqlite::types::ToSql for $nome {
            fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
                Ok(self.texto().into())
            }
        }
        impl rusqlite::types::FromSql for $nome {
            fn column_result(v: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
                match v.as_str()? {
                    $($txt => Ok(Self::$var),)+
                    _ => Err(rusqlite::types::FromSqlError::InvalidType),
                }
            }
        }
    };
}

enum_texto!(TipoCanal { Slack = "slack", Jira = "jira", Bitbucket = "bitbucket" });

enum_texto!(
    /// Por que a mensagem chegou até você.
    Motivo {
        Mencao = "mencao",
        Direta = "direta",
        Resposta = "resposta",
        Ticket = "ticket",
        Outro = "outro",
        Automatico = "automatico",
    }
);

impl Motivo {
    /// Entre várias mensagens pendentes da mesma conversa, vale o motivo mais forte.
    pub fn peso(self) -> u8 {
        match self {
            Self::Mencao => 5,
            Self::Direta => 4,
            Self::Resposta => 3,
            Self::Ticket => 2,
            Self::Outro => 1,
            Self::Automatico => 0,
        }
    }
}

enum_texto!(Estado { Aberta = "aberta", Arquivada = "arquivada", Respondida = "respondida" });
enum_texto!(Efeito { Entra = "entra", Sai = "sai" });

/// Regra do filtro. Com `motivo`, liga ou desliga um tipo de mensagem.
/// Com `instrucao`, foi escrita em português e vale pelas `decisoes` tomadas para cada conversa.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Regra {
    /// `None` enquanto a regra é só uma proposta na tela.
    pub id: Option<i64>,
    pub nome: String,
    #[serde(default)]
    pub nota: String,
    pub motivo: Option<Motivo>,
    pub instrucao: Option<String>,
    pub ligada: bool,
    /// Milissegundos. Depois disso a regra para de valer sozinha.
    pub expira_em: Option<i64>,
    #[serde(default)]
    pub decisoes: Vec<Decisao>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Decisao {
    pub conversa_id: i64,
    pub efeito: Efeito,
}

impl Regra {
    pub fn vale(&self, agora: i64) -> bool {
        self.ligada && self.expira_em.is_none_or(|fim| agora < fim)
    }
}

/// Ordem de decisão: conversa trazida à mão, regras escritas (a primeira da lista vence), motivo.
pub fn entra_na_pilha(conversa_id: i64, motivo: Motivo, forcada: bool, regras: &[Regra], agora: i64) -> bool {
    if forcada {
        return true;
    }
    let vigentes = || regras.iter().filter(|r| r.vale(agora));
    vigentes()
        .filter(|r| r.instrucao.is_some())
        .find_map(|r| r.decisoes.iter().find(|d| d.conversa_id == conversa_id))
        .map(|d| d.efeito == Efeito::Entra)
        .unwrap_or_else(|| vigentes().any(|r| r.motivo == Some(motivo)))
}

pub fn agora_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Lugares (como a chave de um ticket) e etiquetas que nunca entram na pilha.
#[derive(Debug, Default, PartialEq)]
pub struct Ignorados(Vec<String>);

impl Ignorados {
    /// Aceita vírgula, ponto e vírgula ou espaço entre os itens. Maiúsculas não importam.
    pub fn ler(texto: &str) -> Self {
        let mut itens: Vec<String> = vec![];
        for item in texto.split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|i| !i.is_empty()) {
            if !itens.iter().any(|i| igual(i, item)) {
                itens.push(item.into());
            }
        }
        Self(itens)
    }

    pub fn texto(&self) -> String {
        self.0.join(", ")
    }

    /// `etiquetas` vem do banco, uma por linha.
    pub fn contem(&self, lugar: &str, etiquetas: &str) -> bool {
        self.0.iter().any(|i| igual(i, lugar) || etiquetas.lines().any(|e| igual(i, e)))
    }
}

fn igual(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

#[cfg(test)]
mod testes {
    use super::*;

    fn por_motivo(motivo: Motivo, ligada: bool) -> Regra {
        Regra { id: None, nome: String::new(), nota: String::new(), motivo: Some(motivo), instrucao: None, ligada, expira_em: None, decisoes: vec![] }
    }
    fn escrita(conversa_id: i64, efeito: Efeito) -> Regra {
        Regra { motivo: None, instrucao: Some("x".into()), decisoes: vec![Decisao { conversa_id, efeito }], ..por_motivo(Motivo::Outro, true) }
    }

    #[test]
    fn motivo_ligado_entra_e_desligado_fica_fora() {
        let regras = [por_motivo(Motivo::Mencao, true), por_motivo(Motivo::Automatico, false)];
        assert!(entra_na_pilha(1, Motivo::Mencao, false, &regras, 0));
        assert!(!entra_na_pilha(1, Motivo::Automatico, false, &regras, 0));
        assert!(!entra_na_pilha(1, Motivo::Outro, false, &regras, 0));
    }

    #[test]
    fn regra_escrita_vence_o_motivo_e_a_primeira_vence_as_outras() {
        let regras = [escrita(1, Efeito::Sai), escrita(1, Efeito::Entra), escrita(2, Efeito::Entra), por_motivo(Motivo::Mencao, true)];
        assert!(!entra_na_pilha(1, Motivo::Mencao, false, &regras, 0));
        assert!(entra_na_pilha(2, Motivo::Outro, false, &regras, 0));
    }

    #[test]
    fn regra_vencida_nao_vale() {
        let mut r = escrita(1, Efeito::Entra);
        r.expira_em = Some(100);
        assert!(entra_na_pilha(1, Motivo::Outro, false, std::slice::from_ref(&r), 99));
        assert!(!entra_na_pilha(1, Motivo::Outro, false, &[r], 100));
    }

    #[test]
    fn trazida_a_mao_sempre_entra() {
        assert!(entra_na_pilha(1, Motivo::Automatico, true, &[escrita(1, Efeito::Sai)], 0));
    }
}
