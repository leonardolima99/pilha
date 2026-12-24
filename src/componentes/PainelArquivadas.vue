<script setup lang="ts">
import { ref, watch } from 'vue'
import { api } from '../lib/api'
import { painel, retrato, trazerArquivada } from '../lib/pilha'
import { hora, pedido } from '../lib/textos'
import type { Cartao } from '../lib/tipos'
import Icone from './Icone.vue'
import Logo from './Logo.vue'

const lista = ref<Cartao[] | null>(null)
const falha = ref('')
const aberto = ref(0)

// Uma mensagem nova pode tirar uma conversa daqui enquanto a lista está aberta
watch(retrato, async () => {
  try {
    lista.value = await api.arquivadas()
    falha.value = ''
  } catch (e) {
    falha.value = String(e)
  }
}, { immediate: true })
</script>

<template>
  <div class="topo">
    <button class="icone" aria-label="Voltar para a pilha" @click="painel = ''"><Icone nome="volta" /></button>
    <h2>Arquivadas</h2>
  </div>
  <p v-if="falha" class="falha" role="alert">{{ falha }}</p>
  <p v-else-if="lista">
    {{ lista.length ? 'Voltam sozinhas se alguém escrever de novo.' : 'Você ainda não arquivou nada.' }}
  </p>
  <div class="rola">
    <div v-for="c in lista ?? []" :key="c.id" class="item" :class="{ sel: aberto === c.id }">
      <button :aria-expanded="aberto === c.id" @click="aberto = aberto === c.id ? 0 : c.id">
        <Logo :canal="c.canal" />
        <span><small><b>{{ c.quem }}</b>&ensp;{{ c.lugar }}&ensp;{{ hora(c.quando) }}</small>{{ pedido(c) }}</span>
      </button>
      <div v-if="aberto === c.id" class="mais">
        <p>{{ c.ultima }}</p>
        <button @click="trazerArquivada(c.id)">Trazer para a pilha <Icone nome="traz" /></button>
      </div>
    </div>
  </div>
</template>
