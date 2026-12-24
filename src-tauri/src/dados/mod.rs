//! Banco local. `Banco` abre e migra; `fila` cuida das conversas e do envio; `regras`, do filtro.

pub mod fila;
pub mod regras;

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use rusqlite::{params, Connection, OptionalExtension};

use crate::dominio::{agora_ms, Ignorados};
use crate::erro::Resultado;
use crate::ia::Uso;

/// Uma migração por versão. Nunca editar uma já usada: acrescentar outra ao fim.
const MIGRACOES: &[&str] = &[
    include_str!("migracoes/001_inicial.sql"),
    include_str!("migracoes/002_config_da_conta.sql"),
    include_str!("migracoes/003_mencao.sql"),
    include_str!("migracoes/004_etiquetas.sql"),
];

pub struct Banco(Mutex<Connection>);

impl Banco {
    pub fn abrir(caminho: &Path) -> Resultado<Self> {
        if let Some(pasta) = caminho.parent() {
            std::fs::create_dir_all(pasta)?;
        }
        Self::preparar(Connection::open(caminho)?)
    }

    #[cfg(test)]
    pub fn em_memoria() -> Self {
        Self::preparar(Connection::open_in_memory().unwrap()).unwrap()
    }

    fn preparar(mut c: Connection) -> Resultado<Self> {
        c.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA foreign_keys = ON;")?;
        let versao: usize = c.query_row("PRAGMA user_version", [], |l| l.get::<_, i64>(0))? as usize;
        for (i, sql) in MIGRACOES.iter().enumerate().skip(versao) {
            let tx = c.transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", (i + 1) as i64)?;
            tx.commit()?;
        }
        Ok(Self(Mutex::new(c)))
    }

    /// Nunca segurar o retorno através de um `.await`.
    pub fn usar(&self) -> MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub fn preferencia(c: &Connection, chave: &str) -> Resultado<Option<String>> {
    Ok(c.query_row("SELECT valor FROM preferencias WHERE chave = ?1", [chave], |l| l.get(0)).optional()?)
}

pub fn guardar_preferencia(c: &Connection, chave: &str, valor: &str) -> Resultado<()> {
    c.execute(
        "INSERT INTO preferencias (chave, valor) VALUES (?1, ?2) ON CONFLICT (chave) DO UPDATE SET valor = excluded.valor",
        [chave, valor],
    )?;
    Ok(())
}

pub fn ignorados(c: &Connection) -> Resultado<Ignorados> {
    Ok(Ignorados::ler(&preferencia(c, "ignorados")?.unwrap_or_default()))
}

/// Quando, tarefa, modelo, uso e duração em ms.
type UsoGuardado = (i64, String, String, Uso, i64);

/// Todo o consumo guardado, do mais antigo ao mais novo.
pub fn usos(c: &Connection) -> Resultado<Vec<UsoGuardado>> {
    Ok(c.prepare("SELECT quando, tarefa, modelo, tokens_entrada, tokens_saida, duracao_ms FROM uso_ia ORDER BY quando, id")?
        .query_map([], |l| {
            Ok((l.get(0)?, l.get(1)?, l.get(2)?, Uso { entrada: l.get(3)?, saida: l.get(4)? }, l.get(5)?))
        })?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn registrar_uso(c: &Connection, tarefa: &str, modelo: &str, uso: Uso, duracao_ms: i64) -> Resultado<()> {
    c.execute(
        "INSERT INTO uso_ia (quando, tarefa, modelo, tokens_entrada, tokens_saida, duracao_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![agora_ms(), tarefa, modelo, uso.entrada, uso.saida, duracao_ms],
    )?;
    Ok(())
}
