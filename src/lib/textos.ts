import type { Cartao, Motivo, TipoCanal } from './tipos'

export const NOME_CANAL: Record<TipoCanal, string> = { slack: 'Slack', jira: 'Jira', bitbucket: 'Bitbucket' }

const ACAO: Record<Motivo, string> = {
  mencao: 'mencionou você',
  direta: 'escreveu para você',
  resposta: 'respondeu na sua conversa',
  ticket: 'comentou no seu ticket',
  outro: 'escreveu no canal',
  automatico: 'gerou um aviso'
}

export const acao = (c: Cartao) => (c.canal !== 'slack' && c.motivo === 'outro' ? 'comentou' : ACAO[c.motivo])

export const plural = (q: number, um: string, mais: string) => `${q} ${q === 1 ? um : mais}`

/** Sem resumo, o cartão mostra o começo da própria mensagem. */
export const pedido = (c: Cartao) => {
  if (c.resumo) return c.resumo.pedido
  const t = c.ultima.replace(/\s+/g, ' ').trim()
  return t.length > 140 ? `${t.slice(0, 139)}…` : t
}

export const assunto = (c: Cartao) => c.resumo?.assunto || c.titulo || c.lugar

export function hora(ms: number): string {
  const d = new Date(ms)
  const dia = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime()
  const dias = Math.round((dia(new Date()) - dia(d)) / 86_400_000)
  if (dias === 0) return d.toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' })
  if (dias === 1) return 'Ontem'
  return d.toLocaleDateString('pt-BR', { day: '2-digit', month: '2-digit' })
}
