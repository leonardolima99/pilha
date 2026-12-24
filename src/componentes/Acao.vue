<script setup lang="ts">
import Icone from './Icone.vue'

defineProps<{ lado: 'esq' | 'dir'; nome: string; nota: string; disabled?: boolean; abre?: boolean }>()
defineEmits<{ agir: []; abrir: [] }>()
</script>

<template>
  <!-- Quando a nota abre uma lista, ela é um botão à parte: clicar nela não pode disparar a ação -->
  <div :id="lado" class="acao">
    <button class="agir" :disabled="disabled" @click="$emit('agir')">
      <svg
        viewBox="0 0 62 56" fill="none" stroke="#fff" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"
        aria-hidden="true"
      >
        <path :d="lado === 'esq' ? 'M59 28H4M30 3L4 28l26 25' : 'M3 28h55M32 3l26 25-26 25'" />
      </svg>
      <b>{{ nome }}</b><template v-if="!abre">{{ nota }}</template>
    </button>
    <button v-if="abre" class="ver" @click="$emit('abrir')">{{ nota }} <Icone nome="adiante" /></button>
  </div>
</template>
