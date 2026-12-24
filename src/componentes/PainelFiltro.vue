<script setup lang="ts">
import { computed, onMounted, ref, toRaw, watch } from 'vue'
import { api } from '../lib/api'
import { painel, recarregar, retrato } from '../lib/pilha'
import { plural } from '../lib/textos'
import type { Regra } from '../lib/tipos'
import Icone from './Icone.vue'

const atuais = () => structuredClone(toRaw(retrato.value?.regras ?? []).map((r) => toRaw(r)))
const regras = ref<Regra[]>(atuais())
const texto = ref('')
const aviso = ref('')
const pensando = ref(false)
const previa = ref({ entram: 0, saem: 0 })
const campo = ref<HTMLTextAreaElement>()
onMounted(() => campo.value?.focus())

const chave = (rs: Regra[]) => JSON.stringify(rs.map((r) => [r.id, r.ligada]))
const mudou = computed(() => chave(regras.value) !== chave(retrato.value?.regras ?? []))
const frase = computed(() => {
  const { entram, saem } = previa.value
  const partes = [
    entram && `${plural(entram, 'mensagem entra', 'mensagens entram')} na pilha`,
    saem && plural(saem, 'mensagem sai', 'mensagens saem')
  ].filter(Boolean)
  return partes.join(' e ') || 'Nenhuma mensagem de agora muda de lugar'
})

watch(regras, async (rs) => {
  try {
    previa.value = await api.previa(rs)
  } catch (e) {
    aviso.value = String(e)
  }
}, { deep: true })

async function propor() {
  const pedido = texto.value.trim()
  if (!pedido || pensando.value) return
  pensando.value = true
  aviso.value = ''
  try {
    const p = await api.proporRegra(pedido)
    regras.value = [p.regra, ...regras.value]
    aviso.value = p.aviso
    texto.value = ''
  } catch (e) {
    aviso.value = String(e)
  }
  pensando.value = false
}
function enter(e: KeyboardEvent) {
  if (e.isComposing || e.shiftKey) return
  e.preventDefault()
  void propor()
}
async function aplicar() {
  try {
    await api.aplicarFiltro(regras.value)
    await recarregar()
    painel.value = ''
  } catch (e) {
    aviso.value = String(e)
  }
}
function descartar() {
  regras.value = atuais()
  aviso.value = ''
}
const nota = (r: Regra) => [r.id === null && 'Nova', r.nota].filter(Boolean).join(', ')
</script>

<template>
  <div class="topo">
    <button class="icone" aria-label="Voltar para fora da pilha" @click="painel = 'fora'"><Icone nome="volta" /></button>
    <h2>O que entra na pilha</h2>
  </div>
  <label for="pedido" class="peq" style="color: var(--claro)">Diga o que mudar</label>
  <div class="campo">
    <textarea
      id="pedido" ref="campo" v-model="texto" rows="2"
      placeholder="Ex.: até sexta, traz também as perguntas sobre o formulário" @keydown.enter="enter"
    />
    <button class="ir" aria-label="Criar regra" :disabled="pensando" @click="propor"><Icone nome="sobe" /></button>
  </div>
  <p v-if="pensando">Entendendo o pedido…</p>
  <p v-else-if="aviso">{{ aviso }}</p>
  <div class="rola">
    <div v-for="(r, i) in regras" :key="r.id ?? `nova-${r.nome}`" class="regra">
      <label :for="`regra-${i}`">
        {{ r.nome }}<small v-if="nota(r)">{{ nota(r) }}</small>
      </label>
      <button v-if="r.instrucao" class="tirar" @click="regras.splice(i, 1)">Remover</button>
      <input :id="`regra-${i}`" v-model="r.ligada" type="checkbox" role="switch" />
    </div>
  </div>
  <template v-if="mudou">
    <p>{{ frase }}.</p>
    <div class="pe" style="justify-content: start">
      <button class="cheio" @click="aplicar">Aplicar</button>
      <button @click="descartar">Descartar</button>
    </div>
  </template>
</template>
