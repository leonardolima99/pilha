<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import type { Cartao } from '../lib/tipos'
import { alternarMencao } from '../lib/pilha'

defineProps<{ c: Cartao }>()

// A etiqueta fica na primeira linha e o texto começa depois dela: o recuo acompanha a largura
const botao = ref<HTMLElement>()
const recuo = ref(0)
const rolagem = ref(0)
const medidor = new ResizeObserver(() => (recuo.value = botao.value?.offsetWidth ?? 0))
onMounted(() => botao.value && medidor.observe(botao.value))
onUnmounted(() => medidor.disconnect())
const rolou = (e: Event) => (rolagem.value = (e.target as HTMLElement).scrollTop)
</script>

<template>
  <div
    class="fluxo" :style="{ '--recuo': recuo ? `${recuo + 2}px` : '0px', '--rolagem': `${-rolagem}px` }"
    @scroll.capture="rolou"
  >
    <!-- mousedown.prevent: o clique não tira o cursor de onde você está escrevendo -->
    <button
      v-if="c.quemId" ref="botao" type="button" class="mencao" :class="{ fora: c.rascunho.semMencao }"
      :title="c.rascunho.semMencao ? `Mencionar ${c.quem}` : `Tirar a menção a ${c.quem}`"
      :aria-label="c.rascunho.semMencao ? `Mencionar ${c.quem}` : `Tirar a menção a ${c.quem}`"
      @mousedown.prevent @click="alternarMencao"
    >
      <template v-if="c.rascunho.semMencao">@ Mencionar</template>
      <template v-else>
        <span>@{{ c.quem }}</span><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 7l10 10M17 7L7 17" /></svg>
      </template>
    </button>
    <slot />
  </div>
</template>
