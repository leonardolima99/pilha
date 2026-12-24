//! Junta banco, canais e IA. Não conhece a janela: avisa mudanças por uma função recebida.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock, PoisonError, RwLock};
use std::time::{Duration, Instant};

use chrono::{Local, NaiveDate, NaiveTime, TimeZone};
use serde::Serialize;
use tokio::sync::Notify;

use crate::canais::{self, exemplo, jira, Canal, Conta};
use crate::cofre;
use crate::dados::{self, fila, regras, Banco};
use crate::dominio::{agora_ms, entra_na_pilha, Decisao, Efeito, Estado, Regra, TipoCanal};
use crate::erro::{Erro, Resultado};
use crate::ia::{local, nuvem, ConversaCurta, Ia, PedidoAjuste, PedidoRegra, PedidoResumo, Resumo, Uso};
use crate::registro::{Chamada, Registro};

/// Tempo para desfazer antes de a resposta sair de fato.
pub const ESPERA_ENVIO: Duration = Duration::from_secs(6);
/// Limite de resumos por rodada, para um canal recém-conectado não gastar demais de uma vez.
const RESUMOS_POR_RODADA: usize = 30;
const CONVERSAS_NO_FILTRO: usize = 150;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "tipo", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Aviso {
    /// Algo mudou no banco: a interface deve pedir um novo retrato.
    Mudou,
    /// Terminou uma busca, com ou sem novidade.
    Buscou { em: Option<i64> },
    Enviada { conversa_id: i64 },
    Falhou { conversa_id: i64, motivo: String },
}

/// Tudo o que a interface precisa para se desenhar.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Retrato {
    pub pilha: Vec<fila::Cartao>,
    pub fora: Vec<fila::Cartao>,
    pub arquivadas_hoje: i64,
    pub respondidas_hoje: i64,
    pub regras: Vec<Regra>,
    pub exemplo: bool,
    /// Sites do Jira conectados e o e-mail usado.
    pub jira: Option<ContaJira>,
    pub ia: Option<String>,
    /// Tickets e etiquetas que nunca entram na pilha, separados por vírgula.
    pub ignorados: String,
    /// Última busca que deu certo em todos os canais.
    pub buscada_em: Option<i64>,
    /// O sistema negou as senhas: a tela oferece tentar de novo.
    pub cofre_negado: bool,
    pub erros: Vec<String>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct ContaJira {
    pub email: String,
    pub sites: Vec<String>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Previa {
    pub entram: usize,
    pub saem: usize,
}

#[derive(Debug, Serialize)]
pub struct Proposta {
    pub regra: Regra,
    pub aviso: String,
}

pub struct Servico {
    pub banco: Banco,
    ia: RwLock<Option<Arc<dyn Ia>>>,
    registro: OnceLock<Registro>,
    /// Último erro do modelo ao resumir, para a tela mostrar.
    erro_ia: Mutex<Option<String>>,
    /// Conversa e última mensagem que o modelo não resolveu: não gasta de novo com elas.
    sem_jeito: Mutex<HashSet<(i64, i64)>>,
    /// Uma rodada de resumos por vez.
    resumindo: tokio::sync::Mutex<()>,
    cancelar_ajuste: Notify,
    /// Canais já abertos, para reaproveitar conexões e não voltar ao cofre a cada busca.
    canais: Mutex<HashMap<i64, Arc<dyn Canal>>>,
    /// Uma sincronização por vez.
    sincronizando: tokio::sync::Mutex<()>,
    com_erro: AtomicBool,
    /// O sistema negou o cofre. Cada leitura abre um pedido de senha: só tenta de novo se você mandar.
    cofre_negado: AtomicBool,
    avisar: Box<dyn Fn(Aviso) + Send + Sync>,
}

impl Servico {
    pub fn novo(banco: Banco, avisar: impl Fn(Aviso) + Send + Sync + 'static) -> Resultado<Self> {
        fila::retomar_interrompidos(&mut banco.usar())?;
        Ok(Self {
            banco,
            ia: RwLock::new(None),
            registro: OnceLock::new(),
            erro_ia: Mutex::default(),
            sem_jeito: Mutex::default(),
            resumindo: tokio::sync::Mutex::default(),
            cancelar_ajuste: Notify::new(),
            canais: Mutex::default(),
            sincronizando: tokio::sync::Mutex::default(),
            com_erro: AtomicBool::new(true),
            cofre_negado: AtomicBool::new(false),
            avisar: Box::new(avisar),
        })
    }

    fn avisar(&self, a: Aviso) {
        (self.avisar)(a);
    }

    // ---------- IA ----------

    pub fn definir_ia(&self, ia: Option<Arc<dyn Ia>>) {
        *self.ia.write().unwrap_or_else(PoisonError::into_inner) = ia;
        self.sem_jeito.lock().unwrap_or_else(PoisonError::into_inner).clear();
        *self.erro_ia.lock().unwrap_or_else(PoisonError::into_inner) = None;
        self.avisar(Aviso::Mudou);
    }

    /// Mostra ou limpa o erro do modelo. Só avisa a tela quando muda.
    pub fn anotar_erro_da_ia(&self, erro: Option<String>) {
        let mut atual = self.erro_ia.lock().unwrap_or_else(PoisonError::into_inner);
        if *atual != erro {
            *atual = erro;
            drop(atual);
            self.avisar(Aviso::Mudou);
        }
    }

    /// Monta o cliente com a chave guardada no cofre.
    pub fn usar_chave(&self, chave: Option<&str>) -> Resultado<()> {
        let modelo = dados::preferencia(&self.banco.usar(), "modelo")?;
        self.definir_ia(match chave {
            Some(k) => Some(Arc::new(nuvem::Nuvem::nova(k, modelo.as_deref())?)),
            None => None,
        });
        Ok(())
    }

    fn ia(&self) -> Option<Arc<dyn Ia>> {
        self.ia.read().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Passa a gravar o consumo em arquivo. Na primeira vez, leva junto o que já está no banco.
    pub fn registrar_em(&self, pasta: &Path) -> Resultado<()> {
        let r = Registro::em(pasta)?;
        if r.vazio()? {
            for (quando, tarefa, modelo, uso, duracao_ms) in dados::usos(&self.banco.usar())? {
                r.anotar(&Chamada { quando, tarefa: &tarefa, conversa: "", modelo: &modelo, uso, duracao_ms, resultado: "ok" })?;
            }
        }
        let _ = self.registro.set(r);
        Ok(())
    }

    /// Anota toda chamada ao modelo, inclusive as que falham. Uma falha aqui não atrapalha a tarefa.
    fn registrar<T>(&self, tarefa: &str, conversa: &str, ia: &dyn Ia, inicio: Instant, r: Result<&(T, Uso), &Erro>) {
        let (uso, resultado) = match r {
            Ok((_, uso)) => (*uso, "ok".to_string()),
            Err(Erro::IaConversa(e, uso)) => (*uso, e.clone()),
            Err(e) => (Uso::default(), e.to_string()),
        };
        self.anotar_chamada(tarefa, conversa, ia, inicio, uso, &resultado);
    }

    fn anotar_chamada(&self, tarefa: &str, conversa: &str, ia: &dyn Ia, inicio: Instant, uso: Uso, resultado: &str) {
        let duracao_ms = inicio.elapsed().as_millis() as i64;
        let modelo = ia.modelo();
        let no_banco = if uso.entrada + uso.saida > 0 {
            dados::registrar_uso(&self.banco.usar(), tarefa, modelo, uso, duracao_ms)
        } else {
            Ok(())
        };
        let no_arquivo = self.registro.get().map_or(Ok(()), |r| {
            r.anotar(&Chamada { quando: agora_ms(), tarefa, conversa, modelo, uso, duracao_ms, resultado })
        });
        for e in [no_banco, no_arquivo].into_iter().filter_map(Result::err) {
            eprintln!("registro de consumo: {e}");
        }
    }

    // ---------- Leitura ----------

    pub fn retrato(&self) -> Resultado<Retrato> {
        let c = self.banco.usar();
        let regras = regras::listar(&c)?;
        let (pilha, fora) = fila::separar(fila::abertas(&c)?, &regras, agora_ms());
        let hoje = inicio_do_dia(Local::now().date_naive());
        let contas = fila::contas(&c)?;
        let mut erros: Vec<String> = c
            .prepare_cached("SELECT nome || ': ' || erro FROM contas WHERE ativa = 1 AND erro IS NOT NULL")?
            .query_map([], |l| l.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        erros.extend(self.erro_ia.lock().unwrap_or_else(PoisonError::into_inner).clone());
        Ok(Retrato {
            pilha,
            fora,
            arquivadas_hoje: fila::contar_desde(&c, Estado::Arquivada, hoje)?,
            respondidas_hoje: fila::contar_desde(&c, Estado::Respondida, hoje)?,
            regras,
            exemplo: contas.iter().any(|x| x.exemplo),
            jira: conta_jira(&contas),
            ia: self.ia().map(|i| i.modelo().to_string()),
            ignorados: dados::ignorados(&c)?.texto(),
            buscada_em: fila::buscada_em(&c)?,
            cofre_negado: self.cofre_negado.load(Ordering::Relaxed),
            erros,
        })
    }

    // ---------- Canais ----------

    pub fn preparar_exemplo(&self) -> Resultado<()> {
        let c = self.banco.usar();
        if fila::contas(&c)?.is_empty() {
            for canal in [TipoCanal::Slack, TipoCanal::Jira, TipoCanal::Bitbucket] {
                fila::criar_conta(&c, canal, "Exemplo", true)?;
            }
        }
        Ok(())
    }

    pub async fn recomecar_exemplo(&self) -> Resultado<()> {
        fila::apagar_exemplo(&self.banco.usar())?;
        self.preparar_exemplo()?;
        self.sincronizar().await
    }

    /// Confere o token em cada site antes de guardar qualquer coisa. Sem sites, desconecta.
    pub async fn conectar_jira(&self, sites: &[String], email: &str, token: &str) -> Resultado<()> {
        let mut contas = vec![];
        for site in sites {
            let (nome, config) = jira::conectar(site, email, token).await?;
            let config = serde_json::to_string(&config).map_err(|e| Erro::Canal(e.to_string()))?;
            contas.push((nome, config));
        }
        if contas.is_empty() {
            cofre::apagar(cofre::TOKEN_JIRA)?;
        } else {
            cofre::guardar(cofre::TOKEN_JIRA, token)?;
        }
        fila::ligar_contas(&mut self.banco.usar(), TipoCanal::Jira, &contas)?;
        self.canais.lock().unwrap_or_else(PoisonError::into_inner).clear();
        self.avisar(Aviso::Mudou);
        Ok(())
    }

    fn aberto(&self, conta: i64) -> bool {
        self.canais.lock().unwrap_or_else(PoisonError::into_inner).contains_key(&conta)
    }

    /// Lê a chave do modelo no cofre. Pode abrir um pedido do sistema e esperar por você.
    pub fn ler_chave(&self) -> Resultado<()> {
        let pronto = cofre::ler(cofre::CHAVE_IA).and_then(|k| self.usar_chave(k.as_deref()));
        if let Err(e) = &pronto {
            if matches!(e, Erro::Cofre(_)) {
                self.cofre_negado.store(true, Ordering::Relaxed);
            }
            self.anotar_erro_da_ia(Some(format!("Modelo: {e}")));
        }
        pronto
    }

    /// Volta a pedir as senhas ao sistema, só quando você manda.
    pub async fn tentar_cofre(self: &Arc<Self>) -> Resultado<()> {
        self.cofre_negado.store(false, Ordering::Relaxed);
        if self.ia().is_none() {
            let s = Arc::clone(self);
            tokio::task::spawn_blocking(move || s.ler_chave()).await.map_err(|e| Erro::Ia(e.to_string()))??;
        }
        self.sincronizar().await?;
        self.resumir_pendentes().await
    }

    async fn canal(&self, conta: &Conta) -> Resultado<Arc<dyn Canal>> {
        let guardados = || self.canais.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(c) = guardados().get(&conta.id) {
            return Ok(Arc::clone(c));
        }
        let copia = conta.clone();
        let aberto = tokio::task::spawn_blocking(move || canais::abrir(&copia))
            .await
            .map_err(|e| Erro::Canal(e.to_string()))?;
        self.cofre_negado.store(matches!(aberto, Err(Erro::Cofre(_))), Ordering::Relaxed);
        let aberto = aberto?;
        guardados().insert(conta.id, Arc::clone(&aberto));
        Ok(aberto)
    }

    /// Busca em todos os canais. Um canal com erro não impede os outros.
    pub async fn sincronizar(&self) -> Resultado<()> {
        let _vez = self.sincronizando.lock().await;
        let contas = fila::contas(&self.banco.usar())?;
        let (mut novas, mut erros) = (0, 0);
        for conta in contas {
            // O erro já está anotado na conta
            if !conta.exemplo && self.cofre_negado.load(Ordering::Relaxed) && !self.aberto(conta.id) {
                erros += 1;
                continue;
            }
            let lote = match self.canal(&conta).await {
                Ok(canal) => canal.buscar(conta.cursor.as_deref()).await,
                Err(e) => Err(e),
            };
            match lote {
                Ok(lote) => {
                    let mut c = self.banco.usar();
                    novas += fila::salvar_lote(&mut c, conta.id, &lote)?;
                    if conta.exemplo {
                        resumir_exemplo(&mut c, conta.id)?;
                    }
                }
                Err(e) => {
                    fila::anotar_erro_da_conta(&self.banco.usar(), conta.id, &e.to_string())?;
                    erros += 1;
                }
            }
        }
        // Um erro que apareceu ou sumiu também precisa chegar à tela
        let havia = self.com_erro.swap(erros > 0, Ordering::Relaxed);
        if novas > 0 || erros > 0 || havia {
            self.avisar(Aviso::Mudou);
        }
        let em = fila::buscada_em(&self.banco.usar())?;
        self.avisar(Aviso::Buscou { em });
        Ok(())
    }

    /// Resume o que falta. Fora da pilha só gasta modelo se houver regra escrita para avaliar.
    pub async fn resumir_pendentes(&self) -> Resultado<()> {
        let _vez = self.resumindo.lock().await;
        let Some(ia) = self.ia() else { return Ok(()) };
        let (ids, escritas) = {
            let c = self.banco.usar();
            let todas = regras::listar(&c)?;
            let agora = agora_ms();
            let escritas: Vec<(i64, String)> =
                todas.iter().filter(|r| r.vale(agora)).filter_map(|r| Some((r.id?, r.instrucao.clone()?))).collect();
            let mut ids = fila::sem_resumo(&c)?;
            if escritas.is_empty() && !ids.is_empty() {
                let (pilha, _) = fila::separar(fila::abertas(&c)?, &todas, agora);
                ids.retain(|id| pilha.iter().any(|p| p.id == *id));
            }
            (ids, escritas)
        };
        let mut feitos = 0;
        for id in ids {
            if feitos == RESUMOS_POR_RODADA {
                break;
            }
            let (pedido, ate) = {
                let c = self.banco.usar();
                let ate = fila::ultima_mensagem(&c, id)?;
                if self.sem_jeito.lock().unwrap_or_else(PoisonError::into_inner).contains(&(id, ate)) {
                    continue;
                }
                let (origem, titulo) = fila::origem(&c, id)?;
                let falas = fila::falas(&c, id)?;
                (PedidoResumo { origem, titulo, falas, regras: escritas.clone() }, ate)
            };
            let inicio = Instant::now();
            feitos += 1;
            let resposta = ia.resumir(&pedido).await;
            self.registrar("resumir", &pedido.origem, &*ia, inicio, resposta.as_ref());
            // A chave ou o modelo mudou no meio: a próxima rodada usa o novo
            if !self.ia().is_some_and(|atual| Arc::ptr_eq(&atual, &ia)) {
                return Ok(());
            }
            let (resumo, _) = match resposta {
                Ok(r) => r,
                Err(Erro::IaConversa(e, _)) => {
                    eprintln!("resumo da conversa {id}: {e}");
                    self.sem_jeito.lock().unwrap_or_else(PoisonError::into_inner).insert((id, ate));
                    continue;
                }
                Err(e) => {
                    self.anotar_erro_da_ia(Some(format!("Sem resumos novos. {e}")));
                    return Err(e);
                }
            };
            self.anotar_erro_da_ia(None);
            fila::salvar_resumo(&mut self.banco.usar(), id, ate, &resumo, ia.modelo(), &escritas)?;
            self.avisar(Aviso::Mudou);
        }
        Ok(())
    }

    // ---------- Resposta ----------

    /// Passa o rascunho pelo modelo e abre a revisão. `false` se foi cancelado no meio.
    pub async fn ajustar(&self, conversa: i64, mudanca: &str) -> Resultado<bool> {
        let (atual, pedido) = {
            let c = self.banco.usar();
            let atual = fila::rascunho(&c, conversa)?;
            if atual.texto.trim().is_empty() {
                return Err(Erro::Pedido("Escreva a resposta antes de ajustar.".into()));
            }
            // Com um pedido, parte do que está na tela; sem ele, tenta algo diferente da última sugestão
            let anterior = if mudanca.is_empty() { &atual.sugerido } else { &atual.ajustado }.clone();
            let pedido = PedidoAjuste {
                origem: fila::origem(&c, conversa)?.0,
                falas: fila::falas(&c, conversa)?,
                rascunho: atual.texto.clone(),
                anterior,
                mudanca: mudanca.into(),
                aprovadas: fila::aprovadas(&c, 5)?,
            };
            (atual, pedido)
        };
        let (texto, aviso) = match self.ia() {
            None => (local::ajustar(&atual.texto), "Sem modelo conectado. Fiz só um ajuste simples.".to_string()),
            Some(ia) => {
                let inicio = Instant::now();
                let resposta = tokio::select! {
                    r = ia.ajustar(&pedido) => r,
                    () = self.cancelar_ajuste.notified() => {
                        // O provedor pode ter cobrado, mas o consumo não chegou
                        self.anotar_chamada("ajustar", &pedido.origem, &*ia, inicio, Uso::default(), "cancelada");
                        return Ok(false);
                    }
                };
                self.registrar("ajustar", &pedido.origem, &*ia, inicio, resposta.as_ref());
                match resposta {
                    Ok((t, _)) => (t, String::new()),
                    Err(e) => (local::ajustar(&atual.texto), format!("{e} Fiz só um ajuste simples.")),
                }
            }
        };
        let novo = fila::Rascunho { sugerido: texto.clone(), ajustado: texto, revisando: true, aviso, ..atual };
        fila::guardar_rascunho(&self.banco.usar(), conversa, &novo)?;
        Ok(true)
    }

    pub fn cancelar_ajuste(&self) {
        self.cancelar_ajuste.notify_waiters();
    }

    /// Espera o tempo de desfazer e envia. Quem chama roda isto em segundo plano.
    pub async fn enviar_depois(&self, resposta: i64) -> Resultado<()> {
        tokio::time::sleep(ESPERA_ENVIO).await;
        let Some(saida) = fila::comecar_envio(&self.banco.usar(), resposta)? else { return Ok(()) };
        let resultado = match self.canal(&saida.conta).await {
            Ok(canal) => canal.responder(&saida.conversa_externa, &saida.texto, saida.mencionar.as_ref()).await,
            Err(e) => Err(e),
        };
        let conversa_id = saida.conversa_id;
        match resultado {
            Ok(externo) => {
                fila::concluir_envio(&mut self.banco.usar(), resposta, &saida, &externo)?;
                self.avisar(Aviso::Enviada { conversa_id });
            }
            Err(e) => {
                let motivo = format!("A resposta não saiu. {e}");
                fila::falhar_envio(&mut self.banco.usar(), resposta, &motivo)?;
                self.avisar(Aviso::Falhou { conversa_id, motivo });
            }
        }
        Ok(())
    }

    // ---------- Filtro ----------

    /// Transforma o pedido em regra, sem aplicar.
    pub async fn propor_regra(&self, pedido: &str) -> Resultado<Proposta> {
        if pedido.trim().is_empty() {
            return Err(Erro::Pedido("Diga o que mudar no filtro.".into()));
        }
        let conversas: Vec<ConversaCurta> = fila::abertas(&self.banco.usar())?
            .into_iter()
            .rev()
            .take(CONVERSAS_NO_FILTRO)
            .map(|c| ConversaCurta {
                id: c.id,
                origem: format!("{}, {}", c.canal.texto(), c.lugar),
                quem: c.quem,
                texto: format!("{}: {}", c.titulo, c.ultima),
            })
            .collect();
        let p = PedidoRegra { pedido: pedido.trim().into(), hoje: Local::now().format("%Y-%m-%d").to_string(), conversas };
        let (lida, aviso) = match self.ia() {
            None => (local::interpretar(&p), "Sem modelo conectado. Procurei só pelas palavras do pedido.".to_string()),
            Some(ia) => {
                let inicio = Instant::now();
                let resposta = ia.interpretar(&p).await;
                self.registrar("filtrar", "", &*ia, inicio, resposta.as_ref());
                match resposta {
                    Ok((r, _)) => (r, String::new()),
                    Err(e) => (local::interpretar(&p), format!("{e} Procurei só pelas palavras do pedido.")),
                }
            }
        };
        // Só ids que foram mostrados ao modelo valem
        let existe = |id: &i64| p.conversas.iter().any(|c| c.id == *id);
        let entram = lida.entram.iter().map(|id| (*id, Efeito::Entra));
        let saem = lida.saem.iter().filter(|id| !lida.entram.contains(id)).map(|id| (*id, Efeito::Sai));
        let decisoes = entram
            .chain(saem)
            .filter(|(id, _)| existe(id))
            .map(|(conversa_id, efeito)| Decisao { conversa_id, efeito })
            .collect();
        let ou = |s: String| if s.trim().is_empty() { p.pedido.clone() } else { s };
        let regra = Regra {
            id: None,
            nome: ou(lida.nome).chars().take(70).collect(),
            nota: lida.nota.chars().take(50).collect(),
            motivo: None,
            instrucao: Some(ou(lida.instrucao)),
            ligada: true,
            expira_em: lida.ultimo_dia.as_deref().and_then(fim_do_dia),
            decisoes,
        };
        Ok(Proposta { regra, aviso })
    }

    pub fn previa(&self, novas: &[Regra]) -> Resultado<Previa> {
        let c = self.banco.usar();
        let (atuais, agora) = (regras::listar(&c)?, agora_ms());
        let mut p = Previa { entram: 0, saem: 0 };
        for x in fila::abertas(&c)? {
            let dentro = |r: &[Regra]| entra_na_pilha(x.id, x.motivo, x.forcada, r, agora);
            match (dentro(&atuais), dentro(novas)) {
                (false, true) => p.entram += 1,
                (true, false) => p.saem += 1,
                _ => {}
            }
        }
        Ok(p)
    }

    /// Aplica o filtro. O que entra vai para o fim, para não atropelar o cartão da frente.
    pub fn aplicar_filtro(&self, novas: &[Regra]) -> Resultado<()> {
        let mut c = self.banco.usar();
        let agora = agora_ms();
        let (_, fora) = fila::separar(fila::abertas(&c)?, &regras::listar(&c)?, agora);
        regras::aplicar(&mut c, novas)?;
        let (entraram, _) = fila::separar(fora, &regras::listar(&c)?, agora);
        for x in entraram {
            fila::para_o_fim(&c, x.id)?;
        }
        Ok(())
    }
}

fn conta_jira(contas: &[Conta]) -> Option<ContaJira> {
    let minhas = || contas.iter().filter(|c| c.canal == TipoCanal::Jira && !c.exemplo);
    let config: jira::Config = serde_json::from_str(&minhas().next()?.config).ok()?;
    Some(ContaJira { email: config.email, sites: minhas().map(|c| c.nome.clone()).collect() })
}

fn inicio_do_dia(dia: NaiveDate) -> i64 {
    Local.from_local_datetime(&dia.and_time(NaiveTime::MIN)).earliest().map_or(0, |d| d.timestamp_millis())
}

fn fim_do_dia(texto: &str) -> Option<i64> {
    let dia = NaiveDate::parse_from_str(texto.trim(), "%Y-%m-%d").ok()?;
    Some(inicio_do_dia(dia.succ_opt()?))
}

/// Os exemplos já trazem o resumo pronto: nada é gasto com eles.
fn resumir_exemplo(c: &mut rusqlite::Connection, conta: i64) -> Resultado<()> {
    let sem: Vec<(i64, String)> = c
        .prepare("SELECT id, externo_id FROM conversas WHERE conta_id = ?1 AND id NOT IN (SELECT conversa_id FROM resumos)")?
        .query_map([conta], |l| Ok((l.get(0)?, l.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    if sem.is_empty() {
        return Ok(());
    }
    let sementes = exemplo::sementes();
    for (id, externo) in sem {
        if let Some(s) = sementes.iter().find(|s| s.id == externo) {
            let r = Resumo { assunto: s.assunto.clone(), pedido: s.pedido.clone(), detalhe: s.detalhe.clone(), regras: vec![] };
            let ate = fila::ultima_mensagem(c, id)?;
            fila::salvar_resumo(c, id, ate, &r, "exemplo", &[])?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod testes;
