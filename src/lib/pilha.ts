// Estado da tela. A verdade mora no Rust: cada ação chama um comando e pede um novo retrato.
import { computed, nextTick, reactive, ref } from 'vue'
import { api } from './api'
import { NOME_CANAL } from './textos'
import type { Aviso, Cartao, Fala, Retrato } from './tipos'

type Painel = '' | 'fora' | 'arquivadas' | 'filtro' | 'ajustes'
interface Desfazer {
  ids: number[]
  texto: string
  naFrente: boolean
  /** Texto final de um envio; com ele, o aviso espera a confirmação do canal. */
  fim?: string
  pronto?: boolean
}

export const retrato = ref<Retrato | null>(null)
export const painel = ref<Painel>('')
export const erro = ref('')
export const original = ref<Fala[] | null>(null)
export const pedindo = ref(false)
export const ocupado = ref(0)
export const desfazer = ref<Desfazer | null>(null)
/** Muda a cada cartão trocado: recria o elemento e dispara a entrada. */
export const vez = ref(0)
/** O que está sendo digitado. Atualizações vindas do fundo não mexem nisto. */
export const edicao = reactive({ id: 0, texto: '', ajustado: '' })

const cartaoEl = ref<HTMLElement | null>(null)
export const registrarCartao = (el: unknown) => (cartaoEl.value = el as HTMLElement | null)

/** Mensagem nova nunca troca o cartão que está na sua frente. */
const fixo = ref(0)
export const pilha = computed<Cartao[]>(() => {
  const p = retrato.value?.pilha ?? []
  const atual = p.find((c) => c.id === fixo.value)
  return atual ? [atual, ...p.filter((c) => c !== atual)] : p
})
export const fora = computed(() => retrato.value?.fora ?? [])
export const atual = computed<Cartao | undefined>(() => pilha.value[0])
export const revisando = computed(() => !!atual.value?.rascunho.revisando)

let movendo = false
let chegouEm = 0
let relogio = 0
let gravacao = 0
let sujo = false

export async function recarregar(refazerEdicao = false) {
  retrato.value = await api.retrato()
  const c = atual.value
  fixo.value = c?.id ?? 0
  if (c && (refazerEdicao || edicao.id !== c.id))
    Object.assign(edicao, { id: c.id, texto: c.rascunho.texto, ajustado: c.rascunho.ajustado })
}

/** Roda uma ação e mostra o erro, se houver. */
async function tentar(fn: () => Promise<unknown>) {
  erro.value = ''
  try {
    await fn()
    return true
  } catch (e) {
    erro.value = String(e)
    return false
  }
}

// ---------- Gravação do que é digitado ----------

export function digitou() {
  sujo = true
  clearTimeout(gravacao)
  gravacao = window.setTimeout(() => void tentar(gravar), 400)
}

export async function gravar() {
  clearTimeout(gravacao)
  if (!sujo) return
  sujo = false
  const c = retrato.value?.pilha.find((x) => x.id === edicao.id)
  if (!c) return
  const r = c.rascunho
  if (r.revisando) {
    r.ajustado = edicao.ajustado
    await api.guardarRevisao(c.id, edicao.ajustado, true)
  } else {
    Object.assign(r, { texto: edicao.texto, sugerido: '', ajustado: '', aviso: '' })
    await api.guardarRascunho(c.id, edicao.texto)
  }
}

// ---------- Troca de cartão ----------

const calmo = () => matchMedia('(prefers-reduced-motion:reduce)').matches

async function trocar(fn: () => Promise<unknown>, saida?: [number, number]) {
  if (movendo) return
  movendo = true
  try {
    const anima =
      saida && !calmo() && cartaoEl.value
        ? cartaoEl.value.animate(
            [
              { transform: 'none', opacity: 1 },
              { transform: `translate(${saida[0]}px,${saida[1]}px) rotate(${saida[0] / 90}deg)`, opacity: 0 }
            ],
            { duration: 230, easing: 'ease-in', fill: 'forwards' }
          ).finished
        : null
    // O limite evita travar se a janela estiver oculta e a animação não andar
    const pausa = anima && Promise.race([anima, new Promise((r) => setTimeout(r, 400))]).catch(() => {})
    const feito = await tentar(async () => {
      await gravar()
      await fn()
    })
    await pausa
    if (feito) {
      fixo.value = 0
      original.value = null
      pedindo.value = false
    }
    await tentar(async () => {
      const antes = erro.value
      await recarregar()
      erro.value = antes
    })
    vez.value++
    await nextTick()
    if (feito && !calmo())
      cartaoEl.value?.animate([{ transform: 'translateY(-34px) scale(.95)' }, { transform: 'none' }], {
        duration: 240,
        easing: 'cubic-bezier(.2,.7,.2,1)'
      })
  } finally {
    movendo = false
  }
}

function mostrarDesfazer(d: Desfazer, segundos: number) {
  clearTimeout(relogio)
  desfazer.value = d
  if (segundos) relogio = window.setTimeout(() => (desfazer.value = null), segundos * 1000)
}

export function arquivar() {
  const c = atual.value
  if (!c) return
  void trocar(async () => {
    await api.arquivar([c.id])
    mostrarDesfazer({ ids: [c.id], texto: 'Arquivada', naFrente: true }, 6)
  }, [-520, 20])
}

export function arquivarFora() {
  const ids = fora.value.map((c) => c.id)
  void tentar(async () => {
    await api.arquivar(ids)
    mostrarDesfazer({ ids, texto: ids.length === 1 ? '1 arquivada' : `${ids.length} arquivadas`, naFrente: false }, 8)
    painel.value = ''
    await recarregar()
  })
}

function enviar() {
  const c = atual.value
  if (!c) return
  const destino = `para ${c.quem.split(' ')[0]} no ${NOME_CANAL[c.canal]}`
  void trocar(async () => {
    await api.enviar(c.id, edicao.ajustado, c.rascunho.semMencao ? null : c.quemId)
    mostrarDesfazer({ ids: [c.id], texto: `Enviando ${destino}`, fim: `Enviada ${destino}`, naFrente: true }, 0)
  }, [520, 20])
}

export function desfaz() {
  const d = desfazer.value
  if (!d || d.pronto || movendo) return
  clearTimeout(relogio)
  desfazer.value = null
  void trocar(async () => {
    await api.reabrir(d.ids, d.naFrente)
    edicao.id = 0
  })
}

export function paraOFim() {
  const c = atual.value
  if (c && !ocupado.value && pilha.value.length > 1) void trocar(() => api.paraOFim(c.id), [0, 320])
}

export function trazerAba(id: number) {
  if (!ocupado.value) void trocar(() => api.paraFrente(id))
}

export function trazerDeFora(id: number) {
  painel.value = ''
  void trocar(() => api.trazer(id))
}

/** Volta para a frente, mesmo que o filtro a deixasse de fora. */
export function trazerArquivada(id: number) {
  painel.value = ''
  void trocar(async () => {
    if (desfazer.value?.ids.includes(id)) desfazer.value = null
    await api.reabrir([id], true)
    await api.trazer(id)
  })
}

// ---------- Resposta ----------

export async function ajustar(mudanca = '') {
  const c = atual.value
  if (!c || ocupado.value || movendo || !edicao.texto.trim()) return
  ocupado.value = c.id
  pedindo.value = false
  await tentar(async () => {
    await gravar()
    if (!(await api.ajustar(c.id, mudanca))) return
    original.value = null
    chegouEm = Date.now()
    await recarregar(true)
  })
  ocupado.value = 0
}

export function alternarMencao() {
  const c = atual.value
  if (!c || movendo) return
  const r = c.rascunho
  r.semMencao = !r.semMencao
  void tentar(() => api.definirMencao(c.id, !r.semMencao)).then((ok) => {
    if (!ok) r.semMencao = !r.semMencao
  })
}

/** Alterna entre a sugestão e o texto que você escreveu. */
export function alternarVersao() {
  const c = atual.value
  if (!c) return
  edicao.ajustado = edicao.ajustado === edicao.texto ? c.rascunho.sugerido : edicao.texto
  sujo = true
  void tentar(async () => {
    await gravar()
    await recarregar()
  })
}

function voltarAoRascunho(c: Cartao) {
  pedindo.value = false
  void tentar(async () => {
    await gravar()
    await api.guardarRevisao(c.id, edicao.ajustado, false)
    await recarregar()
  })
}

export async function alternarOriginal() {
  const c = atual.value
  if (original.value || !c) {
    original.value = null
    return
  }
  await tentar(async () => (original.value = await api.original(c.id)))
}

/** Direita: Responder → Ajustar → Enviar. */
export function direita(focar: () => void) {
  const c = atual.value
  if (!c || movendo || ocupado.value) return
  if (c.rascunho.revisando) {
    // Um segundo toque sem querer não pode enviar uma versão que você não leu
    if (edicao.ajustado.trim() && Date.now() - chegouEm > 500) enviar()
  } else if (edicao.texto.trim()) void ajustar()
  else focar()
}

/** Esquerda: Arquivar, ou voltar uma etapa. */
export function esquerda() {
  const c = atual.value
  if (!c || movendo) return
  if (ocupado.value) void api.cancelarAjuste()
  else if (c.rascunho.revisando) voltarAoRascunho(c)
  else arquivar()
}

export function recomecar() {
  void trocar(async () => {
    desfazer.value = null
    await api.recomecarExemplo()
    edicao.id = 0
  })
}

export const tentarCofre = () =>
  tentar(async () => {
    await api.tentarCofre()
    await recarregar()
  })

// ---------- Avisos do Rust ----------

export function receber(a: Aviso) {
  if (a.tipo === 'buscou') {
    if (retrato.value) retrato.value.buscadaEm = a.em
    return
  }
  if (a.tipo === 'enviada') {
    const d = desfazer.value
    if (d?.fim && d.ids[0] === a.conversaId) mostrarDesfazer({ ...d, texto: d.fim, pronto: true }, 2.2)
    return
  }
  if (a.tipo === 'falhou') {
    if (desfazer.value?.ids[0] === a.conversaId) desfazer.value = null
    erro.value = a.motivo
  }
  if (!movendo)
    void recarregar().catch((e) => {
      erro.value = String(e)
    })
}
