<script setup lang="ts">
import type { TipoCanal } from '../lib/tipos'
import { NOME_CANAL } from '../lib/textos'

defineProps<{ canal: TipoCanal }>()

const DESENHO: Record<TipoCanal, string> = {
  slack:
    '<path fill="#e01e5a" d="M5 15.2a2.5 2.5 0 1 1-2.500-2.500H5zm1.300 0a2.500 2.500 0 0 1 5 0v6.300a2.500 2.500 0 0 1-5 0z"/><path fill="#36c5f0" d="M8.800 5a2.500 2.500 0 1 1 2.500-2.500V5zm0 1.300a2.500 2.500 0 0 1 0 5H2.500a2.500 2.500 0 0 1 0-5z"/><path fill="#2eb67d" d="M19 8.800a2.500 2.500 0 1 1 2.500 2.500H19zm-1.300 0a2.500 2.500 0 0 1-5 0V2.500a2.500 2.500 0 0 1 5 0z"/><path fill="#ecb22e" d="M15.200 19a2.500 2.500 0 1 1-2.500 2.500V19zm0-1.300a2.500 2.500 0 0 1 0-5h6.300a2.500 2.500 0 0 1 0 5z"/>',
  jira:
    '<path fill="#2684ff" d="M22 1H11.400a4.800 4.800 0 0 0 4.800 4.800h2v1.900A4.800 4.800 0 0 0 23 12.500V2a1 1 0 0 0-1-1z"/><path fill="#1f6fe5" d="M16.700 6.300H6.100a4.800 4.800 0 0 0 4.800 4.800h2V13a4.800 4.800 0 0 0 4.800 4.800V7.300a1 1 0 0 0-1-1z"/><path fill="#0052cc" d="M11.500 11.600H1a4.800 4.800 0 0 0 4.800 4.800h1.900v1.900a4.800 4.800 0 0 0 4.800 4.800V12.600a1 1 0 0 0-1-1z"/>',
  bitbucket:
    '<path fill="#2684ff" fill-rule="evenodd" d="M1.800 2a.8.8 0 0 0-.8.900l3.200 18.300c.1.500.500.800 1 .8h14.200c.4 0 .7-.3.8-.7L23 2.900a.8.8 0 0 0-.8-.9zm12.600 13.200H9.600L8.300 8.500h7.300z"/>',
}
</script>

<template>
  <span class="logo" :title="NOME_CANAL[canal]"><svg viewBox="0 0 24 24" v-html="DESENHO[canal]" /></span>
</template>
