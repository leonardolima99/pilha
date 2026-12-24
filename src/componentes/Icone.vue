<script setup lang="ts">
const TRACO = {
  abre: 'M6 9l6 6 6-6',
  fecha: 'M6 15l6-6 6 6',
  adiante: 'M9 6l6 6-6 6',
  volta: 'M15 6l-6 6 6 6',
  desce: 'M12 4v16M5 13l7 7 7-7',
  traz: 'M4 12h16M13 5l7 7-7 7',
  ok: 'M5 12l5 5 9-10',
  filtro: 'M4 7h10M18 7h2M4 17h2M10 17h10M16 5v4M8 15v4',
  sobe: 'M12 20V4M5 11l7-7 7 7'
}
defineProps<{ nome: keyof typeof TRACO }>()
</script>

<template>
  <svg class="i" viewBox="0 0 24 24" aria-hidden="true"><path :d="TRACO[nome]" /></svg>
</template>
