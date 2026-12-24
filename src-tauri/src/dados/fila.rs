//! Conversas, rascunhos e a fila de envio.

use std::collections::HashMap;

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use super::{ignorados, regras};
use crate::canais::{Conta, Lote, Pessoa, CONTA_APAGADA};
use crate::dominio::{agora_ms, entra_na_pilha, Efeito, Estado, Motivo, Regra, TipoCanal};
use crate::erro::{Erro, Resultado};
use crate::ia::{Fala, Resumo, VERSAO_RESUMO};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cartao {
    pub id: i64,
    pub canal: TipoCanal,
    pub lugar: String,
    pub url: Option<String>,
    pub motivo: Motivo,
    #[serde(skip)]
    pub forcada: bool,
    #[serde(skip)]
    pub etiquetas: String,
    pub quem: String,
    /// Quem a resposta pode mencionar. Vazio para avisos automáticos e contas apagadas.
    pub quem_id: Option<i64>,
    /// Texto da última mensagem recebida.
    pub ultima: String,
    pub quando: i64,
    pub resumo: Option<ResumoCartao>,
    pub titulo: String,
    /// Quando foi arquivada, respondida ou reaberta.
    pub mudou_em: i64,
    /// A sua última mensagem, só nas respondidas.
    pub resposta: Option<String>,
    pub rascunho: Rascunho,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResumoCartao {
    pub assunto: String,
    pub pedido: String,
    pub detalhe: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rascunho {
    pub texto: String,
    pub sugerido: String,
    pub ajustado: String,
    pub revisando: bool,
    pub aviso: String,
    /// Só `definir_mencao` muda: gravar o texto não mexe na escolha.
    pub sem_mencao: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FalaOriginal {
    pub quem: String,
    pub minha: bool,
    pub texto: String,
    pub quando: i64,
}

/// Resposta pronta para sair, com o necessário para o canal.
#[derive(Debug)]
pub struct Saida {
    pub conta: Conta,
    pub conversa_id: i64,
    pub conversa_externa: String,
    pub texto: String,
    pub mencionar: Option<Pessoa>,
}

// ---------- Contas ----------

fn ler_conta(l: &rusqlite::Row<'_>) -> rusqlite::Result<Conta> {
    Ok(Conta { id: l.get(0)?, canal: l.get(1)?, nome: l.get(2)?, exemplo: l.get(3)?, cursor: l.get(4)?, config: l.get(5)? })
}

pub fn contas(c: &Connection) -> Resultado<Vec<Conta>> {
    Ok(c.prepare_cached("SELECT id, canal, nome, exemplo, cursor, config FROM contas WHERE ativa = 1 ORDER BY id")?
        .query_map([], ler_conta)?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn criar_conta(c: &Connection, canal: TipoCanal, nome: &str, exemplo: bool) -> Resultado<i64> {
    c.execute("INSERT INTO contas (canal, nome, exemplo) VALUES (?1, ?2, ?3)", params![canal, nome, exemplo])?;
    Ok(c.last_insert_rowid())
}

/// Liga as contas de um canal e desliga as que não estão na lista. O histórico fica guardado.
/// Os exemplos saem: misturados às mensagens reais, só confundem.
pub fn ligar_contas(c: &mut Connection, canal: TipoCanal, contas: &[(String, String)]) -> Resultado<()> {
    let tx = c.transaction()?;
    if !contas.is_empty() {
        apagar_exemplo(&tx)?;
    }
    tx.execute("UPDATE contas SET ativa = 0, erro = NULL WHERE canal = ?1 AND exemplo = 0", [canal])?;
    for (nome, config) in contas {
        tx.execute(
            "INSERT INTO contas (canal, nome, config) VALUES (?1, ?2, ?3)
             ON CONFLICT (canal, nome) DO UPDATE SET ativa = 1, config = excluded.config",
            params![canal, nome, config],
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub fn apagar_exemplo(c: &Connection) -> Resultado<()> {
    c.execute("DELETE FROM contas WHERE exemplo = 1", [])?;
    Ok(())
}

pub fn anotar_erro_da_conta(c: &Connection, conta: i64, erro: &str) -> Resultado<()> {
    c.execute("UPDATE contas SET erro = ?2 WHERE id = ?1", params![conta, erro])?;
    Ok(())
}

// ---------- Entrada ----------

/// Grava o que o canal trouxe e avança o cursor, tudo ou nada. Devolve quantas mensagens eram novas.
pub fn salvar_lote(c: &mut Connection, conta: i64, lote: &Lote) -> Resultado<usize> {
    let tx = c.transaction()?;
    let mut novas = 0;
    // Conversa → horário da primeira mensagem nova de outra pessoa (None se só há minhas)
    let mut tocadas: HashMap<i64, Option<i64>> = HashMap::new();
    for m in &lote.mensagens {
        let pessoa: i64 = tx.query_row(
            "INSERT INTO pessoas (conta_id, externo_id, nome) VALUES (?1, ?2, ?3)
             ON CONFLICT (conta_id, externo_id) DO UPDATE SET nome = excluded.nome RETURNING id",
            params![conta, m.autor_externo, m.autor],
            |l| l.get(0),
        )?;
        let conversa: i64 = tx.query_row(
            "INSERT INTO conversas (conta_id, externo_id, lugar, titulo, url, motivo, posicao, atualizada_em)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)
             ON CONFLICT (conta_id, externo_id) DO UPDATE
             SET lugar = excluded.lugar, titulo = excluded.titulo, url = coalesce(excluded.url, url)
             RETURNING id",
            params![conta, m.conversa_externa, m.lugar, m.titulo, m.url, m.motivo, m.criada_em],
            |l| l.get(0),
        )?;
        let nova = tx.execute(
            "INSERT OR IGNORE INTO mensagens (conversa_id, pessoa_id, externo_id, minha, motivo, texto, criada_em)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![conversa, pessoa, m.externo_id, m.minha, m.motivo, m.texto, m.criada_em],
        )?;
        if nova == 0 {
            continue;
        }
        novas += 1;
        let primeira = tocadas.entry(conversa).or_default();
        if !m.minha {
            *primeira = Some(primeira.map_or(m.criada_em, |p| p.min(m.criada_em)));
        }
    }
    for (externo, etiquetas) in &lote.etiquetas {
        tx.execute(
            "UPDATE conversas SET etiquetas = ?3 WHERE conta_id = ?1 AND externo_id = ?2",
            params![conta, externo, etiquetas.join("\n")],
        )?;
    }
    for (conversa, primeira) in tocadas {
        reavaliar(&tx, conversa, primeira)?;
    }
    tx.execute(
        "UPDATE contas SET cursor = ?2, sincronizada_em = ?3, erro = NULL WHERE id = ?1",
        params![conta, lote.cursor, agora_ms()],
    )?;
    tx.commit()?;
    Ok(novas)
}

/// Depois de mensagem nova: respondi por fora → sai da pilha; alguém escreveu → volta para ela.
fn reavaliar(c: &Connection, conversa: i64, primeira_nova: Option<i64>) -> Resultado<()> {
    let pendentes: Vec<Motivo> = c
        .prepare_cached(
            "SELECT motivo FROM mensagens WHERE conversa_id = ?1 AND minha = 0 AND criada_em >
             coalesce((SELECT max(criada_em) FROM mensagens WHERE conversa_id = ?1 AND minha = 1), -1)",
        )?
        .query_map([conversa], |l| l.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let Some(motivo) = pendentes.into_iter().max_by_key(|m| m.peso()) else {
        c.execute(
            "UPDATE conversas SET estado = ?2, atualizada_em = ?3 WHERE id = ?1 AND estado = 'aberta'",
            params![conversa, Estado::Respondida, agora_ms()],
        )?;
        return Ok(());
    };
    // Já aberta: só o motivo pode ficar mais forte, o lugar na pilha não muda
    c.execute("UPDATE conversas SET motivo = ?2 WHERE id = ?1", params![conversa, motivo])?;
    if let Some(quando) = primeira_nova {
        c.execute(
            "UPDATE conversas SET estado = 'aberta', forcada = 0, posicao = ?2, atualizada_em = ?3
             WHERE id = ?1 AND estado <> 'aberta'",
            params![conversa, quando, agora_ms()],
        )?;
    }
    Ok(())
}

// ---------- Leitura ----------

/// Na ordem da fila.
pub fn abertas(c: &Connection) -> Resultado<Vec<Cartao>> {
    cartoes(c, Estado::Aberta, "c.posicao, c.id")
}

/// Arquivadas ou respondidas, da última para a mais antiga.
pub fn historico(c: &Connection, estado: Estado) -> Resultado<Vec<Cartao>> {
    const MAXIMO: usize = 200;
    let mut todas = cartoes(c, estado, "c.atualizada_em DESC, c.id DESC")?;
    if estado == Estado::Respondida {
        let saindo = saindo(c)?;
        todas.retain(|x| !saindo.contains(&x.id));
    }
    todas.truncate(MAXIMO);
    Ok(todas)
}

/// Conversas com resposta que ainda dá para desfazer ou que está no meio do envio.
fn saindo(c: &Connection) -> Resultado<Vec<i64>> {
    Ok(c.prepare_cached("SELECT conversa_id FROM respostas WHERE estado IN ('agendada', 'enviando')")?
        .query_map([], |l| l.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

/// Dos canais ligados, sem o que você mandou ignorar.
fn cartoes(c: &Connection, estado: Estado, ordem: &str) -> Resultado<Vec<Cartao>> {
    let ignorados = ignorados(c)?;
    let mut todas: Vec<Cartao> = c.prepare_cached(&format!(
        "SELECT c.id, t.canal, c.lugar, c.url, c.motivo, c.forcada, p.nome, m.texto, m.criada_em, c.titulo,
                r.assunto, r.pedido, r.detalhe,
                coalesce(d.texto, ''), coalesce(d.sugerido, ''), coalesce(d.ajustado, ''),
                coalesce(d.revisando, 0), coalesce(d.aviso, ''), coalesce(d.sem_mencao, 0),
                CASE WHEN m.motivo <> 'automatico' AND p.externo_id <> ?1 THEN p.id END,
                c.etiquetas, c.atualizada_em,
                CASE WHEN c.estado = 'respondida' THEN
                    (SELECT texto FROM mensagens WHERE conversa_id = c.id AND minha = 1
                     ORDER BY criada_em DESC, id DESC LIMIT 1) END
         FROM conversas c
         JOIN contas t ON t.id = c.conta_id
         JOIN mensagens m ON m.id = (SELECT id FROM mensagens WHERE conversa_id = c.id AND minha = 0
                                     ORDER BY criada_em DESC, id DESC LIMIT 1)
         JOIN pessoas p ON p.id = m.pessoa_id
         LEFT JOIN resumos r ON r.conversa_id = c.id AND r.ate_mensagem_id >= m.id
         LEFT JOIN rascunhos d ON d.conversa_id = c.id
         WHERE c.estado = ?2 AND t.ativa = 1 ORDER BY {ordem}",
    ))?
    .query_map(params![CONTA_APAGADA, estado], |l| {
        let assunto: Option<String> = l.get(10)?;
        let resumo = match assunto {
            Some(assunto) => Some(ResumoCartao { assunto, pedido: l.get(11)?, detalhe: l.get(12)? }),
            None => None,
        };
        Ok(Cartao {
            id: l.get(0)?,
            canal: l.get(1)?,
            lugar: l.get(2)?,
            url: l.get(3)?,
            motivo: l.get(4)?,
            forcada: l.get(5)?,
            etiquetas: l.get(20)?,
            quem: l.get(6)?,
            quem_id: l.get(19)?,
            ultima: l.get(7)?,
            quando: l.get(8)?,
            titulo: l.get(9)?,
            mudou_em: l.get(21)?,
            resposta: l.get(22)?,
            resumo,
            rascunho: Rascunho {
                texto: l.get(13)?,
                sugerido: l.get(14)?,
                ajustado: l.get(15)?,
                revisando: l.get(16)?,
                aviso: l.get(17)?,
                sem_mencao: l.get(18)?,
            },
        })
    })?
    .collect::<rusqlite::Result<_>>()?;
    todas.retain(|x| !ignorados.contem(&x.lugar, &x.etiquetas));
    Ok(todas)
}

/// Separa as abertas em (pilha, fora dela), na ordem da fila.
pub fn separar(cartoes: Vec<Cartao>, regras: &[Regra], agora: i64) -> (Vec<Cartao>, Vec<Cartao>) {
    cartoes.into_iter().partition(|c| entra_na_pilha(c.id, c.motivo, c.forcada, regras, agora))
}

pub fn contar_desde(c: &Connection, estado: Estado, desde: i64) -> Resultado<i64> {
    Ok(c.query_row(
        "SELECT count(*) FROM conversas WHERE estado = ?1 AND atualizada_em >= ?2",
        params![estado, desde],
        |l| l.get(0),
    )?)
}

pub fn original(c: &Connection, conversa: i64) -> Resultado<Vec<FalaOriginal>> {
    Ok(c.prepare_cached(
        "SELECT p.nome, m.minha, m.texto, m.criada_em FROM mensagens m JOIN pessoas p ON p.id = m.pessoa_id
         WHERE m.conversa_id = ?1 ORDER BY m.criada_em, m.id",
    )?
    .query_map([conversa], |l| {
        Ok(FalaOriginal { quem: l.get(0)?, minha: l.get(1)?, texto: l.get(2)?, quando: l.get(3)? })
    })?
    .collect::<rusqlite::Result<_>>()?)
}

/// As últimas falas, no formato que vai ao modelo.
pub fn falas(c: &Connection, conversa: i64) -> Resultado<Vec<Fala>> {
    const MAXIMO: usize = 30;
    let todas = original(c, conversa)?;
    let pular = todas.len().saturating_sub(MAXIMO);
    Ok(todas
        .into_iter()
        .skip(pular)
        .map(|f| Fala { quem: if f.minha { "Você".into() } else { f.quem }, texto: f.texto })
        .collect())
}

/// Origem legível, ex.: "slack, #site", e o título da conversa.
pub fn origem(c: &Connection, conversa: i64) -> Resultado<(String, String)> {
    c.query_row(
        "SELECT t.canal || ', ' || c.lugar, c.titulo FROM conversas c JOIN contas t ON t.id = c.conta_id WHERE c.id = ?1",
        [conversa],
        |l| Ok((l.get(0)?, l.get(1)?)),
    )
    .optional()?
    .ok_or_else(|| Erro::Pedido("Esta conversa não existe mais.".into()))
}

/// Quando todos os canais ativos já tinham sido lidos com sucesso.
pub fn buscada_em(c: &Connection) -> Resultado<Option<i64>> {
    Ok(c.query_row("SELECT min(sincronizada_em) FROM contas WHERE ativa = 1", [], |l| l.get(0))?)
}

// ---------- Resumos ----------

/// Conversas abertas de canais reais sem resumo atual. As de exemplo já vêm resumidas; as ignoradas não vão ao modelo.
pub fn sem_resumo(c: &Connection) -> Resultado<Vec<i64>> {
    let ignorados = ignorados(c)?;
    let todas: Vec<(i64, String, String)> = c.prepare_cached(
        "SELECT c.id, c.lugar, c.etiquetas FROM conversas c JOIN contas t ON t.id = c.conta_id
         LEFT JOIN resumos r ON r.conversa_id = c.id
         WHERE c.estado = 'aberta' AND t.ativa = 1 AND t.exemplo = 0 AND (r.conversa_id IS NULL OR r.versao < ?1
            OR r.ate_mensagem_id < (SELECT max(id) FROM mensagens WHERE conversa_id = c.id AND minha = 0))
         ORDER BY c.posicao",
    )?
    .query_map([VERSAO_RESUMO], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))?
    .collect::<rusqlite::Result<_>>()?;
    Ok(todas.into_iter().filter(|(_, lugar, etiquetas)| !ignorados.contem(lugar, etiquetas)).map(|(id, ..)| id).collect())
}

pub fn ultima_mensagem(c: &Connection, conversa: i64) -> Resultado<i64> {
    Ok(c.query_row("SELECT coalesce(max(id), 0) FROM mensagens WHERE conversa_id = ?1", [conversa], |l| l.get(0))?)
}

/// Guarda o resumo e o que ele decidiu para cada regra escrita consultada.
pub fn salvar_resumo(
    c: &mut Connection,
    conversa: i64,
    ate: i64,
    r: &Resumo,
    modelo: &str,
    consultadas: &[(i64, String)],
) -> Resultado<()> {
    let tx = c.transaction()?;
    tx.execute(
        "INSERT INTO resumos (conversa_id, ate_mensagem_id, assunto, pedido, detalhe, modelo, versao, criado_em)
         SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8 WHERE EXISTS (SELECT 1 FROM conversas WHERE id = ?1)
         ON CONFLICT (conversa_id) DO UPDATE SET ate_mensagem_id = excluded.ate_mensagem_id, assunto = excluded.assunto,
            pedido = excluded.pedido, detalhe = excluded.detalhe, modelo = excluded.modelo, versao = excluded.versao,
            criado_em = excluded.criado_em",
        params![conversa, ate, r.assunto, r.pedido, r.detalhe, modelo, VERSAO_RESUMO, agora_ms()],
    )?;
    for (regra, _) in consultadas {
        match r.regras.iter().find(|a| a.id == *regra) {
            Some(a) => regras::decidir(&tx, *regra, conversa, if a.entra { Efeito::Entra } else { Efeito::Sai })?,
            None => {
                tx.execute(
                    "DELETE FROM regra_decisoes WHERE regra_id = ?1 AND conversa_id = ?2",
                    params![regra, conversa],
                )?;
            }
        }
    }
    tx.commit()?;
    Ok(())
}

// ---------- Ordem e estado ----------

pub fn para_frente(c: &Connection, conversa: i64) -> Resultado<()> {
    c.execute(
        "UPDATE conversas SET posicao = (SELECT min(posicao) FROM conversas WHERE estado = 'aberta') - 1 WHERE id = ?1",
        [conversa],
    )?;
    Ok(())
}

pub fn para_o_fim(c: &Connection, conversa: i64) -> Resultado<()> {
    c.execute(
        "UPDATE conversas SET posicao = max(?2, (SELECT max(posicao) FROM conversas WHERE estado = 'aberta') + 1) WHERE id = ?1",
        params![conversa, agora_ms()],
    )?;
    Ok(())
}

/// Traz para a pilha mesmo contra o filtro.
pub fn trazer(c: &Connection, conversa: i64) -> Resultado<()> {
    c.execute("UPDATE conversas SET forcada = 1 WHERE id = ?1", [conversa])?;
    para_frente(c, conversa)
}

/// Devolve uma arquivada ou respondida à frente da pilha, mesmo contra o filtro.
pub fn retomar(c: &mut Connection, conversa: i64) -> Resultado<()> {
    let tx = c.transaction()?;
    if saindo(&tx)?.contains(&conversa) {
        return Err(Erro::Pedido("A resposta ainda está saindo. Espere um instante.".into()));
    }
    tx.execute("UPDATE conversas SET estado = 'aberta', atualizada_em = ?2 WHERE id = ?1", params![conversa, agora_ms()])?;
    trazer(&tx, conversa)?;
    tx.commit()?;
    Ok(())
}

pub fn arquivar(c: &mut Connection, conversas: &[i64]) -> Resultado<()> {
    let tx = c.transaction()?;
    for id in conversas {
        tx.execute(
            "UPDATE conversas SET estado = ?2, atualizada_em = ?3 WHERE id = ?1 AND estado = 'aberta'",
            params![id, Estado::Arquivada, agora_ms()],
        )?;
    }
    tx.commit()?;
    Ok(())
}

/// Desfaz um arquivamento ou um envio que ainda não saiu.
pub fn reabrir(c: &mut Connection, conversas: &[i64], na_frente: bool) -> Resultado<()> {
    let tx = c.transaction()?;
    for id in conversas.iter().rev() {
        let estado: Estado = tx.query_row("SELECT estado FROM conversas WHERE id = ?1", [id], |l| l.get(0))?;
        if estado == Estado::Respondida
            && tx.execute(
                "UPDATE respostas SET estado = 'cancelada' WHERE conversa_id = ?1 AND estado = 'agendada'",
                [id],
            )? == 0
        {
            return Err(Erro::Pedido("A resposta já saiu, não dá mais para desfazer.".into()));
        }
        tx.execute("UPDATE conversas SET estado = 'aberta', atualizada_em = ?2 WHERE id = ?1", params![id, agora_ms()])?;
        if na_frente {
            para_frente(&tx, *id)?;
        }
    }
    tx.commit()?;
    Ok(())
}

// ---------- Rascunhos ----------

pub fn rascunho(c: &Connection, conversa: i64) -> Resultado<Rascunho> {
    Ok(c.query_row(
        "SELECT texto, sugerido, ajustado, revisando, aviso, sem_mencao FROM rascunhos WHERE conversa_id = ?1",
        [conversa],
        |l| {
            Ok(Rascunho {
                texto: l.get(0)?,
                sugerido: l.get(1)?,
                ajustado: l.get(2)?,
                revisando: l.get(3)?,
                aviso: l.get(4)?,
                sem_mencao: l.get(5)?,
            })
        },
    )
    .optional()?
    .unwrap_or_default())
}

pub fn guardar_rascunho(c: &Connection, conversa: i64, r: &Rascunho) -> Resultado<()> {
    c.execute(
        "INSERT INTO rascunhos (conversa_id, texto, sugerido, ajustado, revisando, aviso, atualizado_em)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT (conversa_id) DO UPDATE SET texto = excluded.texto, sugerido = excluded.sugerido,
            ajustado = excluded.ajustado, revisando = excluded.revisando, aviso = excluded.aviso,
            atualizado_em = excluded.atualizado_em",
        params![conversa, r.texto, r.sugerido, r.ajustado, r.revisando, r.aviso, agora_ms()],
    )?;
    Ok(())
}

pub fn definir_mencao(c: &Connection, conversa: i64, mencionar: bool) -> Resultado<()> {
    c.execute(
        "INSERT INTO rascunhos (conversa_id, sem_mencao, atualizado_em) VALUES (?1, ?2, ?3)
         ON CONFLICT (conversa_id) DO UPDATE SET sem_mencao = excluded.sem_mencao, atualizado_em = excluded.atualizado_em",
        params![conversa, !mencionar, agora_ms()],
    )?;
    Ok(())
}

/// Últimas respostas reais, para o modelo pegar o jeito do usuário.
pub fn aprovadas(c: &Connection, quantas: i64) -> Resultado<Vec<String>> {
    Ok(c.prepare_cached(
        "SELECT r.final FROM respostas r JOIN conversas c ON c.id = r.conversa_id JOIN contas t ON t.id = c.conta_id
         WHERE r.estado = 'enviada' AND t.exemplo = 0 ORDER BY r.id DESC LIMIT ?1",
    )?
    .query_map([quantas], |l| l.get(0))?
    .collect::<rusqlite::Result<_>>()?)
}

// ---------- Envio ----------

/// Tira da pilha e guarda a resposta. Ela só sai quando `comecar_envio` a pegar.
/// `mencionar` é a pessoa que estava na tela, mesmo que outra tenha escrito depois.
pub fn agendar(c: &mut Connection, conversa: i64, texto: &str, mencionar: Option<i64>) -> Resultado<i64> {
    let tx = c.transaction()?;
    let r = rascunho(&tx, conversa)?;
    if !r.revisando || texto.trim().is_empty() {
        return Err(Erro::Pedido("Revise a resposta antes de enviar.".into()));
    }
    let pessoa: Option<(String, String)> = match mencionar {
        None => None,
        Some(id) => Some(
            tx.query_row(
                "SELECT p.externo_id, p.nome FROM pessoas p JOIN conversas c ON c.conta_id = p.conta_id
                 WHERE p.id = ?1 AND c.id = ?2",
                [id, conversa],
                |l| Ok((l.get(0)?, l.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| Erro::Pedido("Não achei quem mencionar nesta conversa.".into()))?,
        ),
    };
    let (mencao_id, mencao_nome) = pessoa.unzip();
    let mudou = tx.execute(
        "UPDATE conversas SET estado = ?2, atualizada_em = ?3 WHERE id = ?1 AND estado = 'aberta'",
        params![conversa, Estado::Respondida, agora_ms()],
    )?;
    if mudou == 0 {
        return Err(Erro::Pedido("Esta conversa não está mais aberta.".into()));
    }
    guardar_rascunho(&tx, conversa, &Rascunho { ajustado: texto.into(), aviso: String::new(), ..r.clone() })?;
    tx.execute(
        "INSERT INTO respostas (conversa_id, rascunho, sugerido, final, estado, criada_em, mencao_externo_id, mencao_nome)
         VALUES (?1, ?2, ?3, ?4, 'agendada', ?5, ?6, ?7)",
        params![conversa, r.texto, r.sugerido, texto.trim(), agora_ms(), mencao_id, mencao_nome],
    )?;
    let id = tx.last_insert_rowid();
    tx.commit()?;
    Ok(id)
}

/// Reserva a resposta para envio. `None` se foi desfeita: assim ela nunca sai duas vezes.
pub fn comecar_envio(c: &Connection, resposta: i64) -> Resultado<Option<Saida>> {
    if c.execute("UPDATE respostas SET estado = 'enviando' WHERE id = ?1 AND estado = 'agendada'", [resposta])? == 0 {
        return Ok(None);
    }
    Ok(Some(c.query_row(
        "SELECT t.id, t.canal, t.nome, t.exemplo, t.cursor, t.config, c.id, c.externo_id, r.final,
                r.mencao_externo_id, r.mencao_nome
         FROM respostas r JOIN conversas c ON c.id = r.conversa_id JOIN contas t ON t.id = c.conta_id WHERE r.id = ?1",
        [resposta],
        |l| {
            let mencao: (Option<String>, Option<String>) = (l.get(9)?, l.get(10)?);
            Ok(Saida {
                conta: ler_conta(l)?,
                conversa_id: l.get(6)?,
                conversa_externa: l.get(7)?,
                texto: l.get(8)?,
                mencionar: mencao.0.zip(mencao.1).map(|(externo_id, nome)| Pessoa { externo_id, nome }),
            })
        },
    )?))
}

pub fn concluir_envio(c: &mut Connection, resposta: i64, s: &Saida, externo: &str) -> Resultado<()> {
    let agora = agora_ms();
    let tx = c.transaction()?;
    tx.execute(
        "UPDATE respostas SET estado = 'enviada', externo_id = ?2, enviada_em = ?3 WHERE id = ?1",
        params![resposta, externo, agora],
    )?;
    // Guardada com o id do canal: quando a sincronização a trouxer de volta, não duplica
    let eu: i64 = tx.query_row(
        "INSERT INTO pessoas (conta_id, externo_id, nome) VALUES (?1, 'eu', 'Você')
         ON CONFLICT (conta_id, externo_id) DO UPDATE SET nome = excluded.nome RETURNING id",
        [s.conta.id],
        |l| l.get(0),
    )?;
    let texto = s.mencionar.as_ref().map_or(s.texto.clone(), |p| format!("@{} {}", p.nome, s.texto));
    tx.execute(
        "INSERT OR IGNORE INTO mensagens (conversa_id, pessoa_id, externo_id, minha, motivo, texto, criada_em)
         VALUES (?1, ?2, ?3, 1, 'outro', ?4, ?5)",
        params![s.conversa_id, eu, externo, texto, agora],
    )?;
    tx.execute("DELETE FROM rascunhos WHERE conversa_id = ?1", [s.conversa_id])?;
    tx.commit()?;
    Ok(())
}

/// Devolve a conversa para a frente da pilha com o motivo da falha. O texto continua no rascunho.
pub fn falhar_envio(c: &mut Connection, resposta: i64, motivo: &str) -> Resultado<()> {
    let tx = c.transaction()?;
    let conversa: i64 = tx.query_row(
        "UPDATE respostas SET estado = 'falhou', erro = ?2 WHERE id = ?1 RETURNING conversa_id",
        params![resposta, motivo],
        |l| l.get(0),
    )?;
    tx.execute("UPDATE conversas SET estado = 'aberta', forcada = 1 WHERE id = ?1", [conversa])?;
    para_frente(&tx, conversa)?;
    tx.execute("UPDATE rascunhos SET aviso = ?2, revisando = 1 WHERE conversa_id = ?1", params![conversa, motivo])?;
    tx.commit()?;
    Ok(())
}

/// Ao abrir o app: nada é reenviado sozinho. O que ficou no meio volta para a pilha com um aviso.
pub fn retomar_interrompidos(c: &mut Connection) -> Resultado<()> {
    let presos: Vec<(i64, String)> = c
        .prepare("SELECT id, estado FROM respostas WHERE estado IN ('agendada', 'enviando') ORDER BY id DESC")?
        .query_map([], |l| Ok((l.get(0)?, l.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, estado) in presos {
        let aviso = match estado.as_str() {
            "agendada" => "O app fechou antes do envio. Esta resposta não saiu.",
            _ => "O app fechou durante o envio. Confira no canal se a resposta saiu antes de enviar de novo.",
        };
        falhar_envio(c, id, aviso)?;
    }
    Ok(())
}
