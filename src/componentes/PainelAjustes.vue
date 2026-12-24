<script setup lang="ts">
import { reactive, ref } from 'vue'
import { api } from '../lib/api'
import { painel, recarregar, recomecar, retrato } from '../lib/pilha'
import Icone from './Icone.vue'

const chave = ref('')
const modelo = ref(retrato.value?.ia ?? '')
const ignorados = ref(retrato.value?.ignorados ?? '')
const aviso = ref('')

const mudandoJira = ref(false)
const conectando = ref(false)
const jira = reactive({ sites: '', email: '', token: '' })

function abrirJira() {
  aviso.value = ''
  const c = retrato.value?.jira
  Object.assign(jira, { sites: c?.sites.join(', ') ?? '', email: c?.email ?? '', token: '' })
  mudandoJira.value = true
}
async function conectarJira() {
  if (conectando.value) return
  conectando.value = true
  await fazer(async () => {
    await api.conectarJira(jira.sites, jira.email, jira.token)
    mudandoJira.value = false
  }, 'Jira conectado. Buscando os comentários dos últimos 7 dias.')
  conectando.value = false
}
const desconectarJira = () => fazer(() => api.conectarJira('', '', ''), 'Jira desconectado. O token foi apagado.')

async function fazer(fn: () => Promise<void>, ok: string) {
  aviso.value = ''
  try {
    await fn()
    await recarregar()
    modelo.value = retrato.value?.ia ?? ''
    ignorados.value = retrato.value?.ignorados ?? ''
    aviso.value = ok
  } catch (e) {
    aviso.value = String(e)
  }
  chave.value = ''
  jira.token = ''
}
const guardar = () => chave.value.trim() && fazer(() => api.guardarChave(chave.value), 'Chave guardada no cofre do sistema.')
const remover = () => fazer(() => api.guardarChave(''), 'Chave removida.')
const ignorar = () => fazer(() => api.definirIgnorados(ignorados.value), 'Lista de ignorados salva.')
const trocar = () => fazer(() => api.definirModelo(modelo.value), 'Modelo trocado.')
</script>

<template>
  <div class="topo">
    <button class="icone" aria-label="Voltar para a pilha" @click="painel = ''"><Icone nome="volta" /></button>
    <h2>Ajustes</h2>
  </div>
  <div class="fila">
    <h3>Jira</h3>
    <form v-if="mudandoJira" class="conexao" @submit.prevent="conectarJira">
      <label>Sites, separados por vírgula
        <span class="campo"><input v-model="jira.sites" type="text" required spellcheck="false" autocapitalize="off" placeholder="empresa.atlassian.net" /></span>
      </label>
      <label>E-mail da conta Atlassian
        <span class="campo"><input v-model="jira.email" type="text" inputmode="email" required spellcheck="false" autocapitalize="off" /></span>
      </label>
      <label>Token de API
        <span class="campo"><input v-model="jira.token" type="password" required autocomplete="off" placeholder="Cole o token aqui" /></span>
      </label>
      <p>Crie o token em id.atlassian.com, em Segurança. Ele fica no cofre do sistema.</p>
      <div class="pe">
        <button :disabled="conectando"><b>{{ conectando ? 'Conferindo…' : 'Conectar' }}</b></button>
        <button type="button" @click="mudandoJira = false, aviso = ''">Cancelar</button>
      </div>
    </form>
    <template v-else-if="retrato?.jira">
      <p>Conectado a {{ retrato.jira.sites.join(' e ') }}. As respostas saem como comentário, em seu nome.</p>
      <div class="pe">
        <button @click="abrirJira"><b>Mudar</b></button>
        <button @click="desconectarJira">Desconectar</button>
      </div>
      <label for="ignorados" class="peq" style="color: var(--claro)">Ignorar tickets e etiquetas</label>
      <form class="campo" @submit.prevent="ignorar">
        <input
          id="ignorados" v-model="ignorados" type="text" spellcheck="false" autocapitalize="off"
          placeholder="ABC-123, nome-da-etiqueta"
        />
        <button class="ir" aria-label="Salvar os ignorados"><Icone nome="ok" /></button>
      </form>
      <p>Separe por vírgula. Eles não entram na pilha nem vão ao modelo, e voltam se você tirar da lista.</p>
    </template>
    <template v-else>
      <p>Traz os comentários dos seus tickets e de onde citaram você.</p>
      <div class="pe"><button @click="abrirJira"><b>Conectar o Jira</b></button></div>
    </template>
    <h3 v-if="!mudandoJira">Modelo</h3>
    <template v-if="mudandoJira" />
    <template v-else-if="retrato?.ia">
      <p>O modelo está conectado. As conversas da pilha são enviadas a ele para resumir e ajustar.</p>
      <label for="modelo" class="peq" style="color: var(--claro)">Modelo</label>
      <form class="campo" @submit.prevent="trocar">
        <input id="modelo" v-model="modelo" type="text" spellcheck="false" autocapitalize="off" />
        <button class="ir" aria-label="Trocar o modelo"><Icone nome="ok" /></button>
      </form>
      <div class="pe"><button @click="remover"><b>Remover a chave</b></button></div>
    </template>
    <template v-else>
      <p>Sem modelo, a Pilha corrige só o básico da resposta e não resume mensagens novas.</p>
      <label for="chave" class="peq" style="color: var(--claro)">Chave do modelo</label>
      <form class="campo" @submit.prevent="guardar">
        <input id="chave" v-model="chave" type="password" autocomplete="off" placeholder="Cole a chave aqui" />
        <button class="ir" aria-label="Guardar a chave"><Icone nome="sobe" /></button>
      </form>
      <p>Aceita chaves do Claude e do Gemini. Ela fica no cofre do sistema, nunca no banco. Com ela, as conversas da pilha passam a ser enviadas ao modelo.</p>
    </template>
    <p v-if="aviso" role="status">{{ aviso }}</p>
  </div>
  <div v-if="retrato?.exemplo" class="pe">
    <button @click="painel = '', recomecar()"><b>Recomeçar os exemplos</b></button>
  </div>
</template>
