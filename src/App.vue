<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { api } from './lib/api'
import {
  atual, desfaz, desfazer, direita, edicao, erro, esquerda, fora, gravar, ocupado, original, painel, paraOFim,
  pedindo, pilha, receber, recarregar, registrarCartao, retrato, revisando, tentarCofre, trazerAba, vez
} from './lib/pilha'
import { NOME_CANAL, assunto, plural } from './lib/textos'
import Acao from './componentes/Acao.vue'
import Barra from './componentes/Barra.vue'
import Cartao from './componentes/Cartao.vue'
import Icone from './componentes/Icone.vue'
import Logo from './componentes/Logo.vue'
import PainelAjustes from './componentes/PainelAjustes.vue'
import PainelFiltro from './componentes/PainelFiltro.vue'
import PainelFora from './componentes/PainelFora.vue'
import PainelHistorico from './componentes/PainelHistorico.vue'

const CORES = ['#d3d6e4', '#aeb3c8', '#8b90a9', '#5d627b', '#40445a']
const PAINEIS = {
  fora: PainelFora, arquivadas: PainelHistorico, respondidas: PainelHistorico, filtro: PainelFiltro, ajustes: PainelAjustes
}

const cartao = ref<InstanceType<typeof Cartao>>()
const janela = ref({ l: innerWidth, a: innerHeight })
const medir = () => (janela.value = { l: innerWidth, a: innerHeight })

const alto = computed(() => revisando.value || !!original.value)
const abas = computed(() => {
  const { l, a } = janela.value
  const cabem = a < 600 ? 1 : a < 720 || l < 600 ? 3 : 5
  return pilha.value.slice(1, 1 + Math.min(alto.value ? 2 : 5, cabem)).map((c, i) => ({ c, i })).reverse()
})

const acaoEsq = computed(() => {
  if (ocupado.value) return ['Cancelar', 'seu rascunho fica']
  if (revisando.value) return ['Voltar', 'o rascunho fica salvo']
  return ['Arquivar', plural(retrato.value?.arquivadasHoje ?? 0, 'arquivada hoje', 'arquivadas hoje')]
})
const acaoDir = computed(() => {
  if (ocupado.value) return ['Ajustar', 'só um instante']
  if (revisando.value && atual.value) return ['Enviar', `no ${NOME_CANAL[atual.value.canal]}, em seu nome`]
  if (atual.value && edicao.texto.trim()) return ['Ajustar', 'você revisa antes de enviar']
  return ['Responder', plural(retrato.value?.respondidasHoje ?? 0, 'respondida hoje', 'respondidas hoje')]
})
/** O contador de respondidas só aparece quando não há nada escrito. */
const contando = computed(() => !ocupado.value && !revisando.value && !(atual.value && edicao.texto.trim()))
const paraDireita = () => direita(() => cartao.value?.focar())

function tecla(e: KeyboardEvent) {
  if (e.isComposing) return
  const alvo = e.target as HTMLElement
  const campo = alvo.matches('textarea, input:not([type=checkbox])')
  if (e.key === 'Escape') {
    if (painel.value) painel.value = ''
    else if (ocupado.value) esquerda()
    else if (pedindo.value) pedindo.value = false
    else alvo.blur()
    return
  }
  if (campo || painel.value || e.repeat) return
  const comando = e.metaKey || e.ctrlKey
  const acoes: Record<string, () => void> = comando
    ? { z: desfaz }
    : { ArrowLeft: esquerda, ArrowRight: paraDireita, ArrowDown: paraOFim }
  const acao = e.altKey ? undefined : acoes[e.key]
  if (!acao) return
  e.preventDefault()
  acao()
}

const aoSair = () => void gravar()
let parar: (() => void) | undefined
onMounted(async () => {
  addEventListener('keydown', tecla)
  addEventListener('resize', medir)
  addEventListener('blur', aoSair)
  try {
    parar = await api.ouvir(receber)
    await recarregar()
  } catch (e) {
    erro.value = String(e)
  }
})
onUnmounted(() => {
  removeEventListener('keydown', tecla)
  removeEventListener('resize', medir)
  removeEventListener('blur', aoSair)
  parar?.()
})
</script>

<template>
  <main id="win" :class="{ aberto: painel }">
    <Barra />
    <template v-if="retrato">
      <div id="conta"><b>{{ pilha.length }}</b>para resolver</div>
      <section id="stage" aria-label="Mensagem atual" :style="{ '--abas': `${abas.length * 36}px` }">
        <template v-if="atual">
          <button
            v-for="{ c, i } in abas" :key="c.id" class="tab" title="Trazer para a frente"
            :style="{ marginInline: `${(i + 1) * 3.7}%`, background: CORES[i], color: i > 2 ? '#fff' : undefined }"
            @click="trazerAba(c.id)"
          >
            <span><Logo :canal="c.canal" /><b>{{ c.quem }}</b></span><span>{{ assunto(c) }}</span>
          </button>
          <article id="card" :key="`${atual.id}-${vez}`" :ref="registrarCartao" :class="{ alto }">
            <Cartao ref="cartao" :c="atual" />
          </article>
        </template>
        <div v-else class="vazio">
          <h2>Pilha zerada</h2>
          <p>
            Ninguém está esperando por você agora.
            <template v-if="fora.length">
              {{ plural(fora.length, 'mensagem ficou', 'mensagens ficaram') }} fora da pilha.
            </template>
          </p>
          <button v-if="fora.length" class="cheio" @click="painel = 'fora'">Ver o que ficou de fora</button>
        </div>
      </section>
      <Acao
        lado="esq" :nome="acaoEsq[0]" :nota="acaoEsq[1]" :disabled="!atual" :abre="!ocupado && !revisando"
        @agir="esquerda" @abrir="painel = 'arquivadas'"
      />
      <Acao
        lado="dir" :nome="acaoDir[0]" :nota="acaoDir[1]"
        :disabled="!atual || !!ocupado || (revisando && !edicao.ajustado.trim())" :abre="contando"
        @agir="paraDireita" @abrir="painel = 'respondidas'"
      />
      <button id="fora" @click="painel = 'fora'">{{ fora.length }} fora da pilha <Icone nome="adiante" /></button>
      <div id="fim" aria-live="polite">
        <template v-if="desfazer">
          <Icone nome="ok" /><span>{{ desfazer.texto }}</span>
          <button v-if="!desfazer.pronto" @click="desfaz"><u>Desfazer</u></button>
        </template>
        <button v-else-if="pilha.length > 1" class="down" @click="paraOFim">
          <Icone nome="desce" />Para o fim da pilha
        </button>
      </div>
      <div id="nota">
        <span v-if="erro || retrato.erros.length" class="falha" role="alert">{{ erro || retrato.erros.join(' ') }} </span>
        <template v-else-if="retrato.exemplo">Dados fictícios, nada é enviado. </template>
        <button v-if="retrato.cofreNegado" @click="tentarCofre">Liberar as senhas</button>{{ ' ' }}
        <button @click="painel = 'ajustes'">Ajustes</button>
      </div>
    </template>
    <p v-else-if="erro" class="falha">{{ erro }}</p>

    <div id="veu" @click="painel = ''" />
    <aside id="painel" aria-label="Painel lateral">
      <component :is="PAINEIS[painel]" :key="painel" v-if="painel && retrato" />
    </aside>
  </main>
</template>
