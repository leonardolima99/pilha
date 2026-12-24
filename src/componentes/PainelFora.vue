<script setup lang="ts">
import { ref } from 'vue'
import { arquivarFora, fora, painel, trazerDeFora } from '../lib/pilha'
import { pedido, plural } from '../lib/textos'
import Icone from './Icone.vue'
import Logo from './Logo.vue'

const aberto = ref(0)
</script>

<template>
  <div class="topo">
    <button class="icone" aria-label="Voltar para a pilha" @click="painel = ''"><Icone nome="volta" /></button>
    <h2>Fora da pilha</h2>
  </div>
  <p>
    {{ fora.length
      ? plural(fora.length, 'mensagem que o filtro deixou de fora', 'mensagens que o filtro deixou de fora')
      : 'Nada ficou de fora.' }}
  </p>
  <div class="rola">
    <div v-for="c in fora" :key="c.id" class="item" :class="{ sel: aberto === c.id }">
      <button :aria-expanded="aberto === c.id" @click="aberto = aberto === c.id ? 0 : c.id">
        <Logo :canal="c.canal" />
        <span><small><b>{{ c.quem }}</b>&ensp;{{ c.lugar }}</small>{{ pedido(c) }}</span>
      </button>
      <div v-if="aberto === c.id" class="mais">
        <p>{{ c.ultima }}</p>
        <button @click="trazerDeFora(c.id)">Trazer para a pilha <Icone nome="traz" /></button>
      </div>
    </div>
  </div>
  <div class="pe">
    <button @click="painel = 'filtro'"><Icone nome="filtro" /><b>Ajustar filtro</b></button>
    <button v-if="fora.length" @click="arquivarFora">Arquivar todas</button>
  </div>
</template>
