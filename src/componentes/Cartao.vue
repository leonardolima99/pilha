<script setup lang="ts">
import { computed, nextTick, ref } from 'vue'
import type { Cartao } from '../lib/tipos'
import { NOME_CANAL, acao, hora, pedido } from '../lib/textos'
import {
  ajustar, alternarOriginal, alternarVersao, digitou, direita, edicao, ocupado, original, pedindo
} from '../lib/pilha'
import Icone from './Icone.vue'
import Logo from './Logo.vue'
import Mencao from './Mencao.vue'

const props = defineProps<{ c: Cartao }>()

const campo = ref<HTMLTextAreaElement>()
const mudanca = ref('')
const campoMudanca = ref<HTMLInputElement>()
const esperando = computed(() => ocupado.value === props.c.id)
const minha = computed(() => edicao.ajustado === edicao.texto)

const focar = () => campo.value?.focus()
defineExpose({ focar })

async function pedirMudanca() {
  mudanca.value = ''
  pedindo.value = true
  await nextTick()
  campoMudanca.value?.focus()
}
const compondo = (e: KeyboardEvent) => e.isComposing || e.shiftKey
function enterRascunho(e: KeyboardEvent) {
  if (compondo(e)) return
  e.preventDefault()
  void ajustar()
}
function enterMudanca(e: KeyboardEvent) {
  if (!compondo(e)) void ajustar(mudanca.value)
}
</script>

<template>
  <div class="meta">
    <Logo :canal="c.canal" />
    <div>
      <b>{{ c.quem }}</b> {{ acao(c) }}<small>{{ NOME_CANAL[c.canal] }} · {{ c.lugar }}</small>
    </div>
    <time>{{ hora(c.quando) }}</time>
  </div>

  <template v-if="c.rascunho.revisando">
    <div class="corpo">
      <h2>{{ pedido(c) }}</h2>
      <p class="peq">Você escreveu</p>
      <p class="meu">{{ edicao.texto }}</p>
      <div class="ajuste">
        <div class="linha">
          <label for="ajustado">{{ minha ? 'Sua versão' : 'Versão ajustada' }}</label>
          <span class="peq">Clique para editar</span>
        </div>
        <Mencao :c="c">
          <textarea
            id="ajustado" v-model="edicao.ajustado" rows="2" @input="digitou"
            @keydown.enter.meta.prevent="direita(focar)" @keydown.enter.ctrl.prevent="direita(focar)"
          />
        </Mencao>
      </div>
      <p v-if="c.rascunho.aviso" class="peq">{{ c.rascunho.aviso }}</p>
    </div>
    <div v-if="esperando" class="espera"><i />Ajustando de novo</div>
    <div v-else class="botoes">
      <template v-if="pedindo">
        <input
          id="again" ref="campoMudanca" v-model="mudanca" aria-label="O que mudar na resposta"
          placeholder="O que mudar? Ex.: mais curta" @keydown.enter="enterMudanca"
        />
        <button class="pill" @click="ajustar(mudanca)">Ajustar</button>
      </template>
      <template v-else>
        <button class="pill" @click="pedirMudanca">Ajustar de novo</button>
        <button v-if="c.rascunho.sugerido" class="pill" @click="alternarVersao">
          {{ minha ? 'Usar a ajustada' : 'Usar a minha' }}
        </button>
      </template>
    </div>
  </template>

  <template v-else>
    <div class="corpo">
      <h2>{{ pedido(c) }}</h2>
      <p v-if="!original && c.resumo?.detalhe">{{ c.resumo.detalhe }}</p>
      <div class="linha">
        <span class="peq">{{ c.resumo ? 'Resumo por IA' : 'Ainda sem resumo' }}</span>
        <button class="link" :aria-expanded="!!original" @click="alternarOriginal">
          {{ original ? 'Ocultar' : 'Ver' }} original <Icone :nome="original ? 'fecha' : 'abre'" />
        </button>
      </div>
      <div v-if="original" class="orig">
        <template v-for="(f, i) in original" :key="i">
          <b>{{ f.minha ? 'Você' : f.quem }}</b> <span class="peq">{{ hora(f.quando) }}</span>
          <p>{{ f.texto }}</p>
        </template>
      </div>
    </div>
    <div v-if="esperando" class="espera"><i />Ajustando sua resposta</div>
    <div v-else class="campo">
      <Mencao :c="c">
        <textarea
          ref="campo" v-model="edicao.texto" rows="1" aria-label="Sua resposta" placeholder="Responda do seu jeito"
          @input="digitou" @keydown.enter="enterRascunho"
        />
      </Mencao>
    </div>
  </template>
</template>
