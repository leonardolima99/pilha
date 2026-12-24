//! Porta de entrada da interface. Só converte e repassa: a lógica mora em `servico` e `dados`.
//! `(async)` tira o acesso ao banco da linha principal, para a janela nunca travar.

use std::sync::Arc;

use tauri::State;

use crate::cofre;
use crate::dados::fila::{self, Cartao, FalaOriginal, Rascunho};
use crate::dados::guardar_preferencia;
use crate::dominio::{Estado, Ignorados, Regra};
use crate::erro::{Erro, Resultado};
use crate::ia::nuvem;
use crate::servico::{Previa, Proposta, Retrato, Servico};

type App<'a> = State<'a, Arc<Servico>>;

#[tauri::command(async)]
pub fn retrato(s: App<'_>) -> Resultado<Retrato> {
    s.retrato()
}

#[tauri::command(async)]
pub fn original(s: App<'_>, id: i64) -> Resultado<Vec<FalaOriginal>> {
    fila::original(&s.banco.usar(), id)
}

#[tauri::command(async)]
pub fn arquivadas(s: App<'_>) -> Resultado<Vec<Cartao>> {
    fila::historico(&s.banco.usar(), Estado::Arquivada)
}

#[tauri::command(async)]
pub fn respondidas(s: App<'_>) -> Resultado<Vec<Cartao>> {
    fila::historico(&s.banco.usar(), Estado::Respondida)
}

#[tauri::command(async)]
pub fn retomar(s: App<'_>, id: i64) -> Resultado<()> {
    fila::retomar(&mut s.banco.usar(), id)
}

#[tauri::command(async)]
pub fn arquivar(s: App<'_>, ids: Vec<i64>) -> Resultado<()> {
    fila::arquivar(&mut s.banco.usar(), &ids)
}

#[tauri::command(async)]
pub fn reabrir(s: App<'_>, ids: Vec<i64>, na_frente: bool) -> Resultado<()> {
    fila::reabrir(&mut s.banco.usar(), &ids, na_frente)
}

#[tauri::command(async)]
pub fn para_frente(s: App<'_>, id: i64) -> Resultado<()> {
    fila::para_frente(&s.banco.usar(), id)
}

#[tauri::command(async)]
pub fn para_o_fim(s: App<'_>, id: i64) -> Resultado<()> {
    fila::para_o_fim(&s.banco.usar(), id)
}

#[tauri::command(async)]
pub fn trazer(s: App<'_>, id: i64) -> Resultado<()> {
    fila::trazer(&s.banco.usar(), id)
}

/// Texto novo no rascunho descarta a sugestão antiga.
#[tauri::command(async)]
pub fn guardar_rascunho(s: App<'_>, id: i64, texto: String) -> Resultado<()> {
    fila::guardar_rascunho(&s.banco.usar(), id, &Rascunho { texto, ..Default::default() })
}

#[tauri::command(async)]
pub fn guardar_revisao(s: App<'_>, id: i64, ajustado: String, revisando: bool) -> Resultado<()> {
    let c = s.banco.usar();
    let atual = fila::rascunho(&c, id)?;
    fila::guardar_rascunho(&c, id, &Rascunho { ajustado, revisando, aviso: String::new(), ..atual })
}

#[tauri::command(async)]
pub fn definir_mencao(s: App<'_>, id: i64, mencionar: bool) -> Resultado<()> {
    fila::definir_mencao(&s.banco.usar(), id, mencionar)
}

#[tauri::command]
pub async fn ajustar(s: App<'_>, id: i64, mudanca: String) -> Resultado<bool> {
    s.ajustar(id, mudanca.trim()).await
}

#[tauri::command]
pub fn cancelar_ajuste(s: App<'_>) {
    s.cancelar_ajuste();
}

/// `texto` é exatamente o que está na tela: o que você viu é o que sai.
#[tauri::command(async)]
pub fn enviar(s: App<'_>, id: i64, texto: String, mencionar: Option<i64>) -> Resultado<()> {
    let resposta = fila::agendar(&mut s.banco.usar(), id, &texto, mencionar)?;
    let s = Arc::clone(&s);
    tauri::async_runtime::spawn(async move {
        if let Err(e) = s.enviar_depois(resposta).await {
            eprintln!("envio {resposta}: {e}");
        }
    });
    Ok(())
}

#[tauri::command]
pub async fn propor_regra(s: App<'_>, pedido: String) -> Resultado<Proposta> {
    s.propor_regra(&pedido).await
}

#[tauri::command(async)]
pub fn previa(s: App<'_>, regras: Vec<Regra>) -> Resultado<Previa> {
    s.previa(&regras)
}

#[tauri::command(async)]
pub fn aplicar_filtro(s: App<'_>, regras: Vec<Regra>) -> Resultado<()> {
    s.aplicar_filtro(&regras)
}

/// Guarda a chave no cofre do sistema. Vazia remove.
#[tauri::command(async)]
pub fn guardar_chave(s: App<'_>, chave: String) -> Resultado<()> {
    let chave = chave.trim();
    if chave.is_empty() {
        cofre::apagar(cofre::CHAVE_IA)?;
        return s.usar_chave(None);
    }
    if chave.contains(char::is_whitespace) {
        return Err(Erro::Pedido("A chave não pode ter espaços.".into()));
    }
    s.usar_chave(Some(chave))?;
    cofre::guardar(cofre::CHAVE_IA, chave)?;
    resumir_agora(&s);
    Ok(())
}

/// Não espera a próxima rodada: quem acabou de ligar o modelo quer ver o resultado.
fn resumir_agora(s: &Arc<Servico>) {
    let s = Arc::clone(s);
    tauri::async_runtime::spawn(async move {
        if let Err(e) = s.resumir_pendentes().await {
            eprintln!("resumos: {e}");
        }
    });
}

/// Confere o token nos sites, guarda no cofre e já busca as mensagens. Sem sites, desconecta.
#[tauri::command]
pub async fn conectar_jira(s: App<'_>, sites: String, email: String, token: String) -> Resultado<()> {
    let sites: Vec<String> =
        sites.split([',', ' ', '\n']).map(str::trim).filter(|x| !x.is_empty()).map(Into::into).collect();
    let (email, token) = (email.trim(), token.trim());
    if !sites.is_empty() && (!email.contains('@') || token.is_empty()) {
        return Err(Erro::Pedido("Preencha o e-mail e o token.".into()));
    }
    s.conectar_jira(&sites, email, token).await?;
    let s = Arc::clone(&s);
    tauri::async_runtime::spawn(async move {
        if let Err(e) = s.sincronizar().await {
            eprintln!("sincronização: {e}");
        }
        if let Err(e) = s.resumir_pendentes().await {
            eprintln!("resumos: {e}");
        }
    });
    Ok(())
}

#[tauri::command(async)]
pub fn definir_modelo(s: App<'_>, modelo: String) -> Resultado<()> {
    let modelo = modelo.trim();
    let chave = cofre::ler(cofre::CHAVE_IA)?;
    nuvem::conferir_modelo(modelo, chave.as_deref())?;
    guardar_preferencia(&s.banco.usar(), "modelo", modelo)?;
    s.usar_chave(chave.as_deref())?;
    resumir_agora(&s);
    Ok(())
}

/// Vale na hora. O que deixou de ser ignorado volta para a pilha e pode precisar de resumo.
#[tauri::command(async)]
pub fn definir_ignorados(s: App<'_>, texto: String) -> Resultado<()> {
    guardar_preferencia(&s.banco.usar(), "ignorados", &Ignorados::ler(&texto).texto())?;
    resumir_agora(&s);
    Ok(())
}

#[tauri::command]
pub async fn recomecar_exemplo(s: App<'_>) -> Resultado<()> {
    s.recomecar_exemplo().await
}

#[tauri::command]
pub async fn tentar_cofre(s: App<'_>) -> Resultado<()> {
    s.tentar_cofre().await
}
