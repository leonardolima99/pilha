// Espelho dos tipos em src-tauri/src/{dominio,servico,dados/fila}.rs

export type TipoCanal = 'slack' | 'jira' | 'bitbucket'
export type Motivo = 'mencao' | 'direta' | 'resposta' | 'ticket' | 'outro' | 'automatico'

export interface Rascunho {
  texto: string
  sugerido: string
  ajustado: string
  revisando: boolean
  aviso: string
  semMencao: boolean
}

export interface Cartao {
  id: number
  canal: TipoCanal
  lugar: string
  url: string | null
  motivo: Motivo
  quem: string
  /** Quem a resposta pode mencionar. */
  quemId: number | null
  ultima: string
  quando: number
  titulo: string
  /** Quando foi arquivada ou respondida. */
  mudouEm: number
  /** A sua última mensagem, só nas respondidas. */
  resposta: string | null
  resumo: { assunto: string; pedido: string; detalhe: string } | null
  rascunho: Rascunho
}

export interface Regra {
  id: number | null
  nome: string
  nota: string
  motivo: Motivo | null
  instrucao: string | null
  ligada: boolean
  expiraEm: number | null
  decisoes: { conversaId: number; efeito: 'entra' | 'sai' }[]
}

export interface Retrato {
  pilha: Cartao[]
  fora: Cartao[]
  arquivadasHoje: number
  respondidasHoje: number
  regras: Regra[]
  exemplo: boolean
  jira: { email: string; sites: string[] } | null
  ia: string | null
  /** Tickets e etiquetas, separados por vírgula. */
  ignorados: string
  /** Última busca que deu certo em todos os canais. */
  buscadaEm: number | null
  /** O sistema negou as senhas guardadas. */
  cofreNegado: boolean
  erros: string[]
}

export interface Fala {
  quem: string
  minha: boolean
  texto: string
  quando: number
}

export type Aviso =
  | { tipo: 'mudou' }
  | { tipo: 'buscou'; em: number | null }
  | { tipo: 'enviada'; conversaId: number }
  | { tipo: 'falhou'; conversaId: number; motivo: string }
