<script setup lang="ts">
import { ref, watch } from 'vue'
import { api } from '../lib/api'
import { painel, retomar, retrato } from '../lib/pilha'
import { hora, pedido } from '../lib/textos'
import type { Cartao } from '../lib/tipos'
import Icone from './Icone.vue'
import Logo from './Logo.vue'

const TEXTOS = {
  arquivadas: {
    titulo: 'Arquivadas', nota: 'Voltam sozinhas se alguém escrever de novo.',
    vazio: 'Você ainda não arquivou nada.', voltar: 'Trazer para a pilha'
  },
  respondidas: {
    titulo: 'Respondidas', nota: 'Inclui o que você respondeu direto no canal.',
    vazio: 'Você ainda não respondeu nada.', voltar: 'Responder de novo'
  }
}
// O painel é recriado ao trocar de lista: o tipo não muda durante a vida dele
const tipo = painel.value === 'respondidas' ? 'respondidas' : 'arquivadas'
const t = TEXTOS[tipo]

const lista = ref<Cartao[] | null>(null)
const falha = ref('')
const aberto = ref(0)

// Uma mensagem nova pode tirar uma conversa daqui enquanto a lista está aberta
watch(retrato, async () => {
  try {
    lista.value = await api[tipo]()
    falha.value = ''
  } catch (e) {
    falha.value = String(e)
  }
}, { immediate: true })
</script>

<template>
  <div class="topo">
    <button class="icone" aria-label="Voltar para a pilha" @click="painel = ''"><Icone nome="volta" /></button>
    <h2>{{ t.titulo }}</h2>
  </div>
  <p v-if="falha" class="falha" role="alert">{{ falha }}</p>
  <p v-else-if="lista">{{ lista.length ? t.nota : t.vazio }}</p>
  <div class="rola">
    <div v-for="c in lista ?? []" :key="c.id" class="item" :class="{ sel: aberto === c.id }">
      <button :aria-expanded="aberto === c.id" @click="aberto = aberto === c.id ? 0 : c.id">
        <Logo :canal="c.canal" />
        <span><small><b>{{ c.quem }}</b>&ensp;{{ c.lugar }}&ensp;{{ hora(c.mudouEm) }}</small>{{ pedido(c) }}</span>
      </button>
      <div v-if="aberto === c.id" class="mais">
        <p>{{ c.ultima }}</p>
        <p v-if="c.resposta" class="dita"><b>Você</b> {{ c.resposta }}</p>
        <button @click="retomar(c.id)">{{ t.voltar }} <Icone nome="traz" /></button>
      </div>
    </div>
  </div>
</template>
