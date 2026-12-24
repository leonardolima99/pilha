use rusqlite::{params, Connection};

use crate::dominio::{Decisao, Efeito, Regra};
use crate::erro::Resultado;

pub fn listar(c: &Connection) -> Resultado<Vec<Regra>> {
    let mut regras = c
        .prepare_cached("SELECT id, nome, nota, motivo, instrucao, ligada, expira_em FROM regras ORDER BY ordem, id")?
        .query_map([], |l| {
            Ok(Regra {
                id: l.get(0)?,
                nome: l.get(1)?,
                nota: l.get(2)?,
                motivo: l.get(3)?,
                instrucao: l.get(4)?,
                ligada: l.get(5)?,
                expira_em: l.get(6)?,
                decisoes: vec![],
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut busca = c.prepare_cached("SELECT conversa_id, efeito FROM regra_decisoes WHERE regra_id = ?1")?;
    for r in regras.iter_mut().filter(|r| r.instrucao.is_some()) {
        r.decisoes = busca
            .query_map([r.id], |l| Ok(Decisao { conversa_id: l.get(0)?, efeito: l.get(1)? }))?
            .collect::<rusqlite::Result<_>>()?;
    }
    Ok(regras)
}

/// Troca o filtro pela lista recebida. Decisões de regras que já existiam ficam como estão no
/// banco, porque podem ter chegado novas enquanto a tela estava aberta.
pub fn aplicar(c: &mut Connection, regras: &[Regra]) -> Resultado<()> {
    let tx = c.transaction()?;
    let manter: Vec<i64> = regras.iter().filter_map(|r| r.id).collect();
    for id in listar(&tx)?.iter().filter_map(|r| r.id).filter(|id| !manter.contains(id)) {
        tx.execute("DELETE FROM regras WHERE id = ?1", [id])?;
    }
    for (ordem, r) in regras.iter().enumerate() {
        let ordem = ordem as i64;
        if let Some(id) = r.id {
            tx.execute("UPDATE regras SET ordem = ?2, ligada = ?3 WHERE id = ?1", params![id, ordem, r.ligada])?;
            continue;
        }
        tx.execute(
            "INSERT INTO regras (ordem, nome, nota, motivo, instrucao, ligada, expira_em) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![ordem, r.nome, r.nota, r.motivo, r.instrucao, r.ligada, r.expira_em],
        )?;
        let id = tx.last_insert_rowid();
        for d in &r.decisoes {
            decidir(&tx, id, d.conversa_id, d.efeito)?;
        }
    }
    tx.commit()?;
    Ok(())
}

pub fn decidir(c: &Connection, regra: i64, conversa: i64, efeito: Efeito) -> Resultado<()> {
    // A regra ou a conversa pode ter sido apagada enquanto o modelo respondia
    c.execute(
        "INSERT INTO regra_decisoes (regra_id, conversa_id, efeito)
         SELECT ?1, ?2, ?3 WHERE EXISTS (SELECT 1 FROM regras WHERE id = ?1) AND EXISTS (SELECT 1 FROM conversas WHERE id = ?2)
         ON CONFLICT (regra_id, conversa_id) DO UPDATE SET efeito = excluded.efeito",
        params![regra, conversa, efeito],
    )?;
    Ok(())
}
