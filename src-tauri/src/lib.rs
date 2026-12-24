mod canais;
mod cofre;
mod comandos;
mod dados;
mod dominio;
mod erro;
mod ia;
mod registro;
mod servico;

use std::sync::Arc;
use std::time::Duration;

use tauri::{Emitter, Manager};

use crate::dados::Banco;
use crate::servico::Servico;

const INTERVALO: Duration = Duration::from_secs(60);

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let banco = Banco::abrir(&app.path().app_data_dir()?.join("pilha.db"))?;
            let janela = app.handle().clone();
            let servico = Arc::new(Servico::novo(banco, move |aviso| {
                let _ = janela.emit("pilha", aviso);
            })?);
            // Sem o arquivo de consumo o app continua funcionando
            if let Err(e) = app.path().app_log_dir().map_err(|e| e.to_string())
                .and_then(|p| servico.registrar_em(&p).map_err(|e| e.to_string()))
            {
                eprintln!("log de consumo: {e}");
            }
            servico.preparar_exemplo()?;
            app.manage(Arc::clone(&servico));
            trabalhar_ao_fundo(servico);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            comandos::retrato,
            comandos::original,
            comandos::arquivadas,
            comandos::respondidas,
            comandos::retomar,
            comandos::arquivar,
            comandos::reabrir,
            comandos::para_frente,
            comandos::para_o_fim,
            comandos::trazer,
            comandos::guardar_rascunho,
            comandos::guardar_revisao,
            comandos::definir_mencao,
            comandos::ajustar,
            comandos::cancelar_ajuste,
            comandos::enviar,
            comandos::propor_regra,
            comandos::previa,
            comandos::aplicar_filtro,
            comandos::guardar_chave,
            comandos::conectar_jira,
            comandos::definir_modelo,
            comandos::definir_ignorados,
            comandos::recomecar_exemplo,
            comandos::tentar_cofre,
        ])
        .run(tauri::generate_context!())
        .expect("não foi possível abrir a Pilha");
}

/// Chave, canais e resumos ficam fora da abertura: a janela aparece sem esperar por eles.
fn trabalhar_ao_fundo(servico: Arc<Servico>) {
    let s = Arc::clone(&servico);
    // O cofre pode abrir um pedido de permissão do sistema e esperar por você
    std::thread::spawn(move || {
        if let Err(e) = s.ler_chave() {
            eprintln!("chave do modelo: {e}");
        }
    });
    tauri::async_runtime::spawn(async move {
        loop {
            if let Err(e) = servico.sincronizar().await {
                eprintln!("sincronização: {e}");
            }
            if let Err(e) = servico.resumir_pendentes().await {
                eprintln!("resumos: {e}");
            }
            tokio::time::sleep(INTERVALO).await;
        }
    });
}
