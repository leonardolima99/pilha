import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type { Aviso, Cartao, Fala, Regra, Retrato } from './tipos'

export const api = {
  retrato: () => invoke<Retrato>('retrato'),
  original: (id: number) => invoke<Fala[]>('original', { id }),
  arquivadas: () => invoke<Cartao[]>('arquivadas'),
  respondidas: () => invoke<Cartao[]>('respondidas'),
  retomar: (id: number) => invoke<void>('retomar', { id }),
  arquivar: (ids: number[]) => invoke<void>('arquivar', { ids }),
  reabrir: (ids: number[], naFrente: boolean) => invoke<void>('reabrir', { ids, naFrente }),
  paraFrente: (id: number) => invoke<void>('para_frente', { id }),
  paraOFim: (id: number) => invoke<void>('para_o_fim', { id }),
  trazer: (id: number) => invoke<void>('trazer', { id }),
  guardarRascunho: (id: number, texto: string) => invoke<void>('guardar_rascunho', { id, texto }),
  guardarRevisao: (id: number, ajustado: string, revisando: boolean) =>
    invoke<void>('guardar_revisao', { id, ajustado, revisando }),
  ajustar: (id: number, mudanca: string) => invoke<boolean>('ajustar', { id, mudanca }),
  cancelarAjuste: () => invoke<void>('cancelar_ajuste'),
  definirMencao: (id: number, mencionar: boolean) => invoke<void>('definir_mencao', { id, mencionar }),
  enviar: (id: number, texto: string, mencionar: number | null) => invoke<void>('enviar', { id, texto, mencionar }),
  proporRegra: (pedido: string) => invoke<{ regra: Regra; aviso: string }>('propor_regra', { pedido }),
  previa: (regras: Regra[]) => invoke<{ entram: number; saem: number }>('previa', { regras }),
  aplicarFiltro: (regras: Regra[]) => invoke<void>('aplicar_filtro', { regras }),
  guardarChave: (chave: string) => invoke<void>('guardar_chave', { chave }),
  definirModelo: (modelo: string) => invoke<void>('definir_modelo', { modelo }),
  definirIgnorados: (texto: string) => invoke<void>('definir_ignorados', { texto }),
  /** Sites separados por vírgula. Sem sites, desconecta. */
  conectarJira: (sites: string, email: string, token: string) =>
    invoke<void>('conectar_jira', { sites, email, token }),
  tentarCofre: () => invoke<void>('tentar_cofre'),
  recomecarExemplo: () => invoke<void>('recomecar_exemplo'),
  ouvir: (fn: (a: Aviso) => void) => listen<Aviso>('pilha', (e) => fn(e.payload))
}
