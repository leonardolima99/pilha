//! Consumo do modelo em arquivo, um CSV por mês, para consultar fora do app.
//! Só números e o lugar da conversa: nunca o texto das mensagens nem a chave.

use std::fs::{create_dir_all, read_dir, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::{Local, SecondsFormat, TimeZone};

use crate::erro::Resultado;
use crate::ia::Uso;

const CABECALHO: &str = "quando,tarefa,conversa,modelo,tokens_entrada,tokens_saida,duracao_ms,resultado";

pub struct Chamada<'a> {
    /// Em milissegundos.
    pub quando: i64,
    pub tarefa: &'a str,
    pub conversa: &'a str,
    pub modelo: &'a str,
    pub uso: Uso,
    pub duracao_ms: i64,
    /// "ok", "cancelada" ou a frase do erro.
    pub resultado: &'a str,
}

pub struct Registro(PathBuf);

impl Registro {
    pub fn em(pasta: &Path) -> Resultado<Self> {
        create_dir_all(pasta)?;
        Ok(Self(pasta.into()))
    }

    pub fn vazio(&self) -> Resultado<bool> {
        Ok(!read_dir(&self.0)?.flatten().any(|a| a.file_name().to_string_lossy().starts_with("uso-ia-")))
    }

    pub fn anotar(&self, c: &Chamada) -> Resultado<()> {
        let quando = Local.timestamp_millis_opt(c.quando).single().unwrap_or_else(Local::now);
        let arquivo = self.0.join(format!("uso-ia-{}.csv", quando.format("%Y-%m")));
        let mut a = OpenOptions::new().create(true).append(true).open(arquivo)?;
        let mut linha = String::new();
        if a.metadata()?.len() == 0 {
            linha = format!("{CABECALHO}\n");
        }
        linha += &format!(
            "{},{},{},{},{},{},{},{}\n",
            quando.to_rfc3339_opts(SecondsFormat::Secs, false), campo(c.tarefa), campo(c.conversa), campo(c.modelo),
            c.uso.entrada, c.uso.saida, c.duracao_ms, campo(c.resultado)
        );
        // Uma escrita só, para a linha nunca sair pela metade
        Ok(a.write_all(linha.as_bytes())?)
    }
}

fn campo(t: &str) -> String {
    if t.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", t.replace('"', "\"\"").replace(['\n', '\r'], " "))
    } else {
        t.into()
    }
}
