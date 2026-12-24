use std::sync::Mutex;

use async_trait::async_trait;

use super::*;
use crate::canais::{Lote, Recebida};
use crate::dominio::Motivo;
use crate::ia::{RegraAplicada, RegraLida, Uso};

fn servico() -> Servico {
    Servico::novo(Banco::em_memoria(), |_| {}).unwrap()
}
async fn com_exemplo() -> Servico {
    let s = servico();
    s.preparar_exemplo().unwrap();
    s.sincronizar().await.unwrap();
    s
}
fn recebida(conversa: &str, id: &str, minha: bool, motivo: Motivo, criada_em: i64) -> Recebida {
    Recebida {
        conversa_externa: conversa.into(), lugar: "#site".into(), titulo: "T".into(), url: None, externo_id: id.into(),
        autor_externo: if minha { "eu".into() } else { "ana".into() }, autor: "Ana".into(), minha, motivo,
        texto: format!("texto {id}"), criada_em,
    }
}
fn receber(s: &Servico, conta: i64, mensagens: Vec<Recebida>) -> usize {
    fila::salvar_lote(&mut s.banco.usar(), conta, &Lote { mensagens, cursor: Some("1".into()), ..Lote::default() }).unwrap()
}
fn conta_real(s: &Servico) -> i64 {
    fila::criar_conta(&s.banco.usar(), TipoCanal::Slack, "real", false).unwrap()
}
fn ids(cartoes: &[fila::Cartao]) -> Vec<i64> {
    cartoes.iter().map(|c| c.id).collect()
}
async fn revisar(s: &Servico, id: i64, texto: &str) {
    fila::guardar_rascunho(&s.banco.usar(), id, &fila::Rascunho { texto: texto.into(), ..Default::default() }).unwrap();
    assert!(s.ajustar(id, "").await.unwrap());
}

/// Modelo falso: guarda o que recebeu e devolve o combinado.
#[derive(Default)]
struct Falsa {
    vistos: Mutex<Vec<PedidoAjuste>>,
    resumos: Mutex<usize>,
    regra: RegraLida,
    aplicar: Option<(i64, bool)>,
    trava: bool,
}
#[async_trait]
impl Ia for Falsa {
    fn modelo(&self) -> &str {
        "falso"
    }
    async fn resumir(&self, _: &PedidoResumo) -> Resultado<(Resumo, Uso)> {
        *self.resumos.lock().unwrap() += 1;
        let regras = self.aplicar.map(|(id, entra)| RegraAplicada { id, entra }).into_iter().collect();
        Ok((Resumo { assunto: "A".into(), pedido: "P?".into(), detalhe: String::new(), regras }, Uso { entrada: 10, saida: 5 }))
    }
    async fn ajustar(&self, p: &PedidoAjuste) -> Resultado<(String, Uso)> {
        if self.trava {
            std::future::pending::<()>().await;
        }
        let mut v = self.vistos.lock().unwrap();
        v.push(p.clone());
        Ok((format!("versão {}", v.len()), Uso::default()))
    }
    async fn interpretar(&self, _: &PedidoRegra) -> Resultado<(RegraLida, Uso)> {
        Ok((self.regra.clone(), Uso::default()))
    }
}

#[tokio::test]
async fn exemplo_abre_com_oito_na_pilha_ja_resumidas_e_nao_duplica() {
    let s = com_exemplo().await;
    s.sincronizar().await.unwrap();
    let r = s.retrato().unwrap();
    assert_eq!((r.pilha.len(), r.fora.len()), (8, 8));
    assert!(r.pilha.iter().all(|c| c.resumo.is_some()));
    assert!(r.exemplo && r.erros.is_empty());
}

#[tokio::test]
async fn canal_sem_conexao_mostra_erro_e_nao_derruba_os_outros() {
    let s = com_exemplo().await;
    conta_real(&s);
    s.sincronizar().await.unwrap();
    let r = s.retrato().unwrap();
    assert_eq!((r.pilha.len(), r.erros.len()), (8, 1));
}

#[tokio::test]
async fn ordem_arquivar_e_desfazer() {
    let s = com_exemplo().await;
    let antes = ids(&s.retrato().unwrap().pilha);
    fila::para_o_fim(&s.banco.usar(), antes[0]).unwrap();
    let depois = ids(&s.retrato().unwrap().pilha);
    assert_eq!((depois[0], depois[7]), (antes[1], antes[0]));

    fila::arquivar(&mut s.banco.usar(), &[depois[0]]).unwrap();
    let r = s.retrato().unwrap();
    assert_eq!((r.pilha.len(), r.arquivadas_hoje), (7, 1));
    fila::reabrir(&mut s.banco.usar(), &[depois[0]], true).unwrap();
    assert_eq!(ids(&s.retrato().unwrap().pilha), depois);
}

#[tokio::test]
async fn mensagem_nova_reabre_e_resposta_por_fora_tira_da_pilha() {
    let s = servico();
    let conta = conta_real(&s);
    assert_eq!(receber(&s, conta, vec![recebida("c", "1", false, Motivo::Mencao, 100)]), 1);
    assert_eq!(receber(&s, conta, vec![recebida("c", "1", false, Motivo::Mencao, 100)]), 0);
    let id = s.retrato().unwrap().pilha[0].id;

    // Comentário comum depois da menção não rebaixa o motivo
    receber(&s, conta, vec![recebida("c", "2", false, Motivo::Outro, 200)]);
    assert_eq!(ids(&s.retrato().unwrap().pilha), [id]);

    receber(&s, conta, vec![recebida("c", "3", true, Motivo::Outro, 300)]);
    assert!(s.retrato().unwrap().pilha.is_empty());

    receber(&s, conta, vec![recebida("c", "4", false, Motivo::Resposta, 400)]);
    assert_eq!(s.retrato().unwrap().pilha[0].ultima, "texto 4");
}

#[tokio::test(start_paused = true)]
async fn envio_espera_sai_uma_vez_e_vira_minha_mensagem() {
    let s = com_exemplo().await;
    let id = s.retrato().unwrap().pilha[0].id;
    revisar(&s, id, "pode sim").await;
    let resposta = fila::agendar(&mut s.banco.usar(), id, "Pode sim.", None).unwrap();
    assert!(!ids(&s.retrato().unwrap().pilha).contains(&id));

    s.enviar_depois(resposta).await.unwrap();
    s.enviar_depois(resposta).await.unwrap();
    let falas = fila::original(&s.banco.usar(), id).unwrap();
    assert_eq!(falas.iter().filter(|f| f.minha && f.texto == "Pode sim.").count(), 1);
    assert!(fila::reabrir(&mut s.banco.usar(), &[id], true).is_err());
    assert_eq!(s.retrato().unwrap().respondidas_hoje, 1);
}

#[tokio::test(start_paused = true)]
async fn desfazer_impede_o_envio_e_devolve_a_revisao() {
    let s = com_exemplo().await;
    let id = s.retrato().unwrap().pilha[0].id;
    revisar(&s, id, "pode sim").await;
    let resposta = fila::agendar(&mut s.banco.usar(), id, "Editado.", None).unwrap();
    fila::reabrir(&mut s.banco.usar(), &[id], true).unwrap();
    s.enviar_depois(resposta).await.unwrap();

    assert!(fila::original(&s.banco.usar(), id).unwrap().iter().all(|f| f.texto != "Editado."));
    let r = &s.retrato().unwrap().pilha[0];
    assert_eq!((r.id, r.rascunho.ajustado.as_str(), r.rascunho.revisando), (id, "Editado.", true));
}

#[tokio::test(start_paused = true)]
async fn falha_no_canal_devolve_para_a_frente_com_o_texto() {
    let s = servico();
    let conta = conta_real(&s);
    receber(&s, conta, vec![recebida("a", "1", false, Motivo::Mencao, 1), recebida("b", "2", false, Motivo::Mencao, 2)]);
    let id = s.retrato().unwrap().pilha[1].id;
    revisar(&s, id, "ok").await;
    let resposta = fila::agendar(&mut s.banco.usar(), id, "Ok.", None).unwrap();
    s.enviar_depois(resposta).await.unwrap();
    let r = &s.retrato().unwrap().pilha[0];
    assert_eq!((r.id, r.rascunho.ajustado.as_str()), (id, "Ok."));
    assert!(r.rascunho.aviso.starts_with("A resposta não saiu."));
}

#[tokio::test]
async fn sem_revisao_nada_e_agendado() {
    let s = com_exemplo().await;
    let id = s.retrato().unwrap().pilha[0].id;
    assert!(fila::agendar(&mut s.banco.usar(), id, "direto", None).is_err());
}

#[tokio::test]
async fn app_fechado_no_meio_nao_reenvia_sozinho() {
    let s = com_exemplo().await;
    let id = s.retrato().unwrap().pilha[3].id;
    revisar(&s, id, "ok").await;
    fila::agendar(&mut s.banco.usar(), id, "Ok.", None).unwrap();
    let s = Servico::novo(s.banco, |_| {}).unwrap();
    let r = s.retrato().unwrap();
    assert_eq!(r.pilha[0].id, id);
    assert!(r.pilha[0].rascunho.aviso.contains("não saiu"));
}

#[tokio::test]
async fn ajuste_usa_a_versao_certa_como_base_e_pode_ser_cancelado() {
    let s = com_exemplo().await;
    let ia = Arc::new(Falsa::default());
    s.definir_ia(Some(ia.clone()));
    let id = s.retrato().unwrap().pilha[0].id;
    revisar(&s, id, "ok").await;
    s.ajustar(id, "mais curta").await.unwrap();
    {
        let v = ia.vistos.lock().unwrap();
        assert_eq!((v[0].anterior.as_str(), v[1].anterior.as_str(), v[1].mudanca.as_str()), ("", "versão 1", "mais curta"));
    }
    s.definir_ia(Some(Arc::new(Falsa { trava: true, ..Default::default() })));
    let (feito, ()) = tokio::join!(s.ajustar(id, ""), async {
        tokio::task::yield_now().await;
        s.cancelar_ajuste();
    });
    assert!(!feito.unwrap());
    assert_eq!(s.retrato().unwrap().pilha[0].rascunho.ajustado, "versão 2");
}

#[tokio::test]
async fn regra_proposta_tem_previa_e_so_vale_depois_de_aplicar() {
    let s = com_exemplo().await;
    let r = s.retrato().unwrap();
    let (dentro, fora) = (r.pilha[0].id, r.fora[0].id);
    s.definir_ia(Some(Arc::new(Falsa {
        regra: RegraLida { nome: "Teste".into(), entram: vec![fora, 9999], saem: vec![dentro], ..Default::default() },
        ..Default::default()
    })));
    let p = s.propor_regra("troca").await.unwrap();
    assert_eq!(p.regra.decisoes.len(), 2);
    let mut novas = vec![p.regra];
    novas.extend(r.regras);
    assert_eq!(s.previa(&novas).unwrap(), Previa { entram: 1, saem: 1 });
    assert_eq!(s.retrato().unwrap().pilha.len(), 8);

    s.aplicar_filtro(&novas).unwrap();
    let r = s.retrato().unwrap();
    assert_eq!(r.pilha.last().unwrap().id, fora);
    assert!(ids(&r.fora).contains(&dentro));
    assert_eq!(r.regras.len(), 6);

    // Trazer à mão vence a regra que tirou; remover a regra devolve o filtro de antes
    fila::trazer(&s.banco.usar(), dentro).unwrap();
    assert_eq!(s.retrato().unwrap().pilha[0].id, dentro);
    s.aplicar_filtro(&r.regras[1..]).unwrap();
    assert_eq!(s.retrato().unwrap().pilha.len(), 8);
}

#[tokio::test]
async fn regra_escrita_vale_para_mensagem_que_chega_depois_e_resumo_nao_repete() {
    let s = servico();
    let conta = conta_real(&s);
    let regra = Regra {
        id: None, nome: "R".into(), nota: String::new(), motivo: None, instrucao: Some("formulário entra".into()),
        ligada: true, expira_em: None, decisoes: vec![],
    };
    s.aplicar_filtro(&[regra]).unwrap();
    let id = s.retrato().unwrap().regras[0].id.unwrap();
    let ia = Arc::new(Falsa { aplicar: Some((id, true)), ..Default::default() });
    s.definir_ia(Some(ia.clone()));
    receber(&s, conta, vec![recebida("c", "1", false, Motivo::Outro, 1)]);
    assert!(s.retrato().unwrap().pilha.is_empty());
    s.resumir_pendentes().await.unwrap();
    s.resumir_pendentes().await.unwrap();
    assert_eq!(s.retrato().unwrap().pilha.len(), 1);
    assert_eq!(*ia.resumos.lock().unwrap(), 1);

    receber(&s, conta, vec![recebida("c", "2", false, Motivo::Outro, 2)]);
    assert!(s.retrato().unwrap().pilha[0].resumo.is_none(), "resumo velho não aparece");
    s.resumir_pendentes().await.unwrap();
    assert_eq!(*ia.resumos.lock().unwrap(), 2);
}

#[tokio::test]
async fn sem_regra_escrita_so_a_pilha_gasta_modelo() {
    let s = servico();
    let conta = conta_real(&s);
    let ia = Arc::new(Falsa::default());
    s.definir_ia(Some(ia.clone()));
    receber(&s, conta, vec![recebida("a", "1", false, Motivo::Mencao, 1), recebida("b", "2", false, Motivo::Automatico, 2)]);
    s.resumir_pendentes().await.unwrap();
    assert_eq!(*ia.resumos.lock().unwrap(), 1);
}

#[test]
fn ultimo_dia_vale_ate_o_fim() {
    assert_eq!(fim_do_dia("2026-12-25"), Some(inicio_do_dia(NaiveDate::from_ymd_opt(2026, 12, 26).unwrap())));
    assert_eq!(fim_do_dia("sexta"), None);
}

#[tokio::test]
async fn ligar_o_jira_tira_os_exemplos_e_desligar_esconde_sem_apagar() {
    let s = com_exemplo().await;
    let config = r#"{"email":"a@b.c","base":"https://x.atlassian.net","eu":"1"}"#.to_string();
    fila::ligar_contas(&mut s.banco.usar(), TipoCanal::Jira, &[("x.atlassian.net".into(), config.clone())]).unwrap();
    let r = s.retrato().unwrap();
    assert!(r.pilha.is_empty() && r.fora.is_empty() && !r.exemplo);
    assert_eq!(r.jira, Some(ContaJira { email: "a@b.c".into(), sites: vec!["x.atlassian.net".into()] }));

    let conta = fila::contas(&s.banco.usar()).unwrap()[0].id;
    receber(&s, conta, vec![recebida("1", "c1", false, Motivo::Mencao, 10)]);
    assert_eq!(s.retrato().unwrap().pilha.len(), 1);
    fila::ligar_contas(&mut s.banco.usar(), TipoCanal::Jira, &[]).unwrap();
    let r = s.retrato().unwrap();
    assert!(r.pilha.is_empty() && r.jira.is_none());

    // Religar mantém a conta, o histórico e o ponto de leitura
    fila::ligar_contas(&mut s.banco.usar(), TipoCanal::Jira, &[("x.atlassian.net".into(), config)]).unwrap();
    assert_eq!(s.retrato().unwrap().pilha.len(), 1);
    assert_eq!(fila::contas(&s.banco.usar()).unwrap()[0].cursor.as_deref(), Some("1"));
}

/// Modelo que falha sempre do mesmo jeito e conta as tentativas.
struct Quebrada(fn(String) -> Erro, std::sync::atomic::AtomicUsize);
#[async_trait]
impl Ia for Quebrada {
    fn modelo(&self) -> &str {
        "quebrada"
    }
    async fn resumir(&self, _: &PedidoResumo) -> Resultado<(Resumo, Uso)> {
        self.1.fetch_add(1, Ordering::Relaxed);
        Err((self.0)("Falhou.".into()))
    }
    async fn ajustar(&self, _: &PedidoAjuste) -> Resultado<(String, Uso)> {
        unreachable!()
    }
    async fn interpretar(&self, _: &PedidoRegra) -> Resultado<(RegraLida, Uso)> {
        unreachable!()
    }
}

#[tokio::test]
async fn erro_do_modelo_aparece_na_tela_e_some_quando_volta() {
    let s = servico();
    let conta = conta_real(&s);
    receber(&s, conta, vec![recebida("a", "1", false, Motivo::Mencao, 1), recebida("b", "2", false, Motivo::Mencao, 2)]);
    let ia = Arc::new(Quebrada(Erro::Ia, Default::default()));
    s.definir_ia(Some(ia.clone()));
    assert!(s.resumir_pendentes().await.is_err());
    // Para na primeira falha: as outras dariam no mesmo
    assert_eq!(ia.1.load(Ordering::Relaxed), 1);
    assert_eq!(s.retrato().unwrap().erros, ["Sem resumos novos. Falhou."]);
    s.definir_ia(Some(Arc::new(Falsa::default())));
    s.resumir_pendentes().await.unwrap();
    let r = s.retrato().unwrap();
    assert!(r.erros.is_empty() && r.pilha.iter().all(|c| c.resumo.is_some()));
}

#[tokio::test]
async fn conversa_recusada_nao_trava_as_outras_nem_gasta_de_novo() {
    let s = servico();
    let conta = conta_real(&s);
    receber(&s, conta, vec![recebida("a", "1", false, Motivo::Mencao, 1), recebida("b", "2", false, Motivo::Mencao, 2)]);
    let ia = Arc::new(Quebrada(|e| Erro::IaConversa(e, Uso { entrada: 7, saida: 1 }), Default::default()));
    s.definir_ia(Some(ia.clone()));
    s.resumir_pendentes().await.unwrap();
    s.resumir_pendentes().await.unwrap();
    assert_eq!(ia.1.load(Ordering::Relaxed), 2);
}

#[tokio::test]
async fn cofre_negado_nao_pede_a_senha_de_novo_sozinho() {
    let s = servico();
    let conta = conta_real(&s);
    s.cofre_negado.store(true, Ordering::Relaxed);
    s.sincronizar().await.unwrap();
    // Se tentasse abrir o canal, a conta ganharia um erro e a marca seria refeita
    let erro: Option<String> =
        s.banco.usar().query_row("SELECT erro FROM contas WHERE id = ?1", [conta], |l| l.get(0)).unwrap();
    assert_eq!(erro, None);
    assert!(s.retrato().unwrap().cofre_negado);
}

#[tokio::test]
async fn consumo_vai_para_o_arquivo_com_o_historico_e_as_falhas() {
    let pasta = std::env::temp_dir().join(format!("pilha-teste-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&pasta);
    let s = servico();
    let conta = conta_real(&s);
    dados::registrar_uso(&s.banco.usar(), "resumir", "antigo", Uso { entrada: 1, saida: 2 }, 3).unwrap();
    s.registrar_em(&pasta).unwrap();
    receber(&s, conta, vec![recebida("a", "1", false, Motivo::Mencao, 1)]);
    s.definir_ia(Some(Arc::new(Quebrada(|_| Erro::IaConversa("Não, \"nada\".".into(), Uso { entrada: 7, saida: 1 }), Default::default()))));
    s.resumir_pendentes().await.unwrap();
    s.definir_ia(Some(Arc::new(Falsa::default())));
    s.resumir_pendentes().await.unwrap();
    // Reabrir não repete o histórico
    let outro = servico();
    dados::registrar_uso(&outro.banco.usar(), "resumir", "antigo", Uso::default(), 3).unwrap();
    outro.registrar_em(&pasta).unwrap();

    let arquivos: Vec<_> = std::fs::read_dir(&pasta).unwrap().flatten().collect();
    assert_eq!(arquivos.len(), 1);
    let texto = std::fs::read_to_string(arquivos[0].path()).unwrap();
    std::fs::remove_dir_all(&pasta).unwrap();
    let linhas: Vec<&str> = texto.lines().collect();
    assert_eq!(linhas.len(), 4, "{texto}");
    assert!(linhas[0].starts_with("quando,tarefa,conversa,modelo,"));
    assert!(linhas[1].contains(",resumir,,antigo,1,2,3,ok"));
    assert!(linhas[2].contains(",resumir,\"slack, #site\",quebrada,7,1,") && linhas[2].ends_with(",\"Não, \"\"nada\"\".\""));
    assert!(linhas[3].contains(",falso,10,5,") && linhas[3].ends_with(",ok"));
    // O texto das mensagens nunca vai para o arquivo
    assert!(!texto.contains("texto 1"));
}

/// Canal que guarda o que mandaram publicar.
#[derive(Default)]
struct Gravador(Mutex<Vec<(String, Option<crate::canais::Pessoa>)>>);
#[async_trait]
impl Canal for Gravador {
    async fn buscar(&self, _: Option<&str>) -> Resultado<Lote> {
        Ok(Lote::default())
    }
    async fn responder(&self, _: &str, texto: &str, mencionar: Option<&crate::canais::Pessoa>) -> Resultado<String> {
        self.0.lock().unwrap().push((texto.into(), mencionar.cloned()));
        Ok("r1".into())
    }
}

#[tokio::test(start_paused = true)]
async fn mencao_vai_para_quem_estava_na_tela() {
    let s = servico();
    let conta = conta_real(&s);
    let canal = Arc::new(Gravador::default());
    s.canais.lock().unwrap().insert(conta, canal.clone());
    receber(&s, conta, vec![recebida("a", "1", false, Motivo::Mencao, 1)]);
    let c = s.retrato().unwrap().pilha.remove(0);
    assert!(c.quem_id.is_some() && !c.rascunho.sem_mencao);
    revisar(&s, c.id, "ok").await;
    // Outra pessoa escreve entre você ler e enviar
    let mut outra = recebida("a", "2", false, Motivo::Mencao, 2);
    (outra.autor_externo, outra.autor) = ("bia".into(), "Bia".into());
    receber(&s, conta, vec![outra]);
    let resposta = fila::agendar(&mut s.banco.usar(), c.id, "Pode.", c.quem_id).unwrap();
    s.enviar_depois(resposta).await.unwrap();
    let ana = crate::canais::Pessoa { externo_id: "ana".into(), nome: "Ana".into() };
    assert_eq!(*canal.0.lock().unwrap(), [("Pode.".to_string(), Some(ana))]);
    assert_eq!(fila::original(&s.banco.usar(), c.id).unwrap().last().unwrap().texto, "@Ana Pode.");
    // A menção não entra no que o modelo usa para aprender o seu jeito
    assert_eq!(fila::aprovadas(&s.banco.usar(), 5).unwrap(), ["Pode."]);
}

#[tokio::test]
async fn tirar_a_mencao_resiste_ao_texto_e_ao_ajuste() {
    let s = servico();
    let conta = conta_real(&s);
    receber(&s, conta, vec![recebida("a", "1", false, Motivo::Mencao, 1)]);
    let id = s.retrato().unwrap().pilha[0].id;
    fila::definir_mencao(&s.banco.usar(), id, false).unwrap();
    revisar(&s, id, "ok").await;
    let r = &s.retrato().unwrap().pilha[0].rascunho;
    assert!(r.sem_mencao && r.revisando && r.texto == "ok");
    fila::definir_mencao(&s.banco.usar(), id, true).unwrap();
    let r = &s.retrato().unwrap().pilha[0].rascunho;
    assert!(!r.sem_mencao && r.revisando && r.texto == "ok");
}

#[tokio::test]
async fn aviso_automatico_e_conta_apagada_nao_recebem_mencao() {
    let s = servico();
    let conta = conta_real(&s);
    let mut apagada = recebida("b", "2", false, Motivo::Mencao, 2);
    apagada.autor_externo = crate::canais::CONTA_APAGADA.into();
    receber(&s, conta, vec![recebida("a", "1", false, Motivo::Automatico, 1), apagada]);
    let r = s.retrato().unwrap();
    assert_eq!(r.pilha.len() + r.fora.len(), 2);
    assert!(r.pilha.iter().chain(&r.fora).all(|c| c.quem_id.is_none()));
}

#[tokio::test]
async fn ignorados_saem_e_voltam_sem_buscar_de_novo_e_nao_gastam_modelo() {
    let s = servico();
    let conta = conta_real(&s);
    let mut b = recebida("b", "2", false, Motivo::Mencao, 2);
    b.lugar = "ABC-7".into();
    receber(&s, conta, vec![recebida("a", "1", false, Motivo::Mencao, 1), b, recebida("c", "3", false, Motivo::Mencao, 3)]);
    // A etiqueta chega depois, sem mensagem nova
    let etiquetas = vec![("a".to_string(), vec!["web".to_string(), "Depois".to_string()])];
    fila::salvar_lote(&mut s.banco.usar(), conta, &Lote { etiquetas, ..Lote::default() }).unwrap();
    let ignorar = |x: &str| dados::guardar_preferencia(&s.banco.usar(), "ignorados", x).unwrap();
    let total = || s.retrato().unwrap().pilha.len();
    assert_eq!(total(), 3);
    ignorar("abc-7, depois");
    assert_eq!(total(), 1);
    let ia = Arc::new(Falsa::default());
    s.definir_ia(Some(ia.clone()));
    s.resumir_pendentes().await.unwrap();
    assert_eq!(*ia.resumos.lock().unwrap(), 1);
    ignorar("");
    assert_eq!(total(), 3);
}

#[test]
fn ignorados_aceitam_qualquer_separador_e_nao_repetem() {
    use crate::dominio::Ignorados;
    let i = Ignorados::ler(" ABC-1,abc-1 ;\n depois  ");
    assert_eq!(i.texto(), "ABC-1, depois");
    assert!(i.contem("abc-1", "") && i.contem("X-1", "web\nDepois") && !i.contem("ABC-10", "web"));
    assert!(!Ignorados::ler("").contem("", ""));
}

#[tokio::test]
async fn arquivadas_da_mais_recente_para_a_antiga_e_voltam_mesmo_contra_o_filtro() {
    let s = servico();
    let conta = conta_real(&s);
    receber(&s, conta, vec![recebida("a", "1", false, Motivo::Mencao, 1), recebida("b", "2", false, Motivo::Outro, 2)]);
    let r = s.retrato().unwrap();
    let (a, b) = (r.pilha[0].id, r.fora[0].id);
    let arquivadas = || ids(&fila::historico(&s.banco.usar(), Estado::Arquivada).unwrap());
    fila::arquivar(&mut s.banco.usar(), &[a]).unwrap();
    std::thread::sleep(Duration::from_millis(3));
    fila::arquivar(&mut s.banco.usar(), &[b]).unwrap();
    assert_eq!(arquivadas(), [b, a]);
    // "b" estava fora do filtro: trazer de volta precisa pôr na pilha, não no "fora"
    fila::retomar(&mut s.banco.usar(), b).unwrap();
    assert_eq!((arquivadas(), ids(&s.retrato().unwrap().pilha)), (vec![a], vec![b]));
    // Comentário novo tira da lista sozinho
    receber(&s, conta, vec![recebida("a", "3", false, Motivo::Mencao, 3)]);
    assert!(arquivadas().is_empty());
}

#[tokio::test(start_paused = true)]
async fn respondidas_mostram_a_resposta_so_depois_de_sair_e_podem_ser_retomadas() {
    let s = servico();
    let conta = conta_real(&s);
    s.canais.lock().unwrap().insert(conta, Arc::new(Gravador::default()));
    receber(&s, conta, vec![recebida("a", "1", false, Motivo::Mencao, 1)]);
    let id = s.retrato().unwrap().pilha[0].id;
    let respondidas = || fila::historico(&s.banco.usar(), Estado::Respondida).unwrap();
    revisar(&s, id, "ok").await;
    let resposta = fila::agendar(&mut s.banco.usar(), id, "Pode.", None).unwrap();
    assert!(respondidas().is_empty(), "ainda dá para desfazer");
    assert!(fila::retomar(&mut s.banco.usar(), id).is_err(), "não pode sair e voltar ao mesmo tempo");
    s.enviar_depois(resposta).await.unwrap();
    assert_eq!(respondidas()[0].resposta.as_deref(), Some("Pode."));
    fila::retomar(&mut s.banco.usar(), id).unwrap();
    let r = s.retrato().unwrap();
    assert!(respondidas().is_empty() && r.pilha[0].id == id && r.pilha[0].rascunho.texto.is_empty());
    assert_eq!(r.pilha[0].resposta, None);
}
