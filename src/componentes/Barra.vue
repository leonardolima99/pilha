<script setup lang="ts">
import { computed } from 'vue'
import { retrato } from '../lib/pilha'
import { hora } from '../lib/textos'

const jira = computed(() => {
  const sites = retrato.value?.jira?.sites ?? []
  if (!sites.length) return ''
  return sites.length === 1 ? sites[0].replace('.atlassian.net', '') : `${sites.length} sites`
})
const comErro = computed(() => !!retrato.value?.erros.length)
</script>

<template>
  <!-- O texto não recebe cliques: a barra toda arrasta a janela -->
  <!-- A margem segue a do conteúdo; a dos botões da janela fica em tauri.conf.json -->
  <header class="barra" data-tauri-drag-region>
    <template v-if="retrato">
      <span class="estado" :class="{ ruim: comErro, bom: jira && !comErro }">
        <i />{{ jira ? `Jira: ${jira}` : retrato.exemplo ? 'Exemplos' : 'Jira desconectado' }}
      </span>
      <span class="largo">{{ retrato.ia ?? 'Sem modelo' }}</span>
      <span v-if="retrato.buscadaEm" class="largo">Última busca {{ hora(retrato.buscadaEm) }}</span>
    </template>
  </header>
</template>
