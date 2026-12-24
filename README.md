# Pilha

Uma mensagem por vez. Lê o resumo, responde do seu jeito, revisa a versão ajustada e só então envia.

```bash
pnpm install
pnpm tauri:dev     # desenvolvimento
pnpm test:rust     # testes do núcleo
pnpm tauri:build   # gera src-tauri/target/release/bundle/macos/Pilha.app
```

## Onde fica cada coisa

| Pasta | Papel |
|---|---|
| `src-tauri/src/dominio.rs` | Tipos e a regra que decide o que entra na pilha |
| `src-tauri/src/dados/` | SQLite: migrações, fila, rascunhos, envio, regras |
| `src-tauri/src/canais/` | Contrato `Canal` e um arquivo por serviço |
| `src-tauri/jira/` | SDK próprio da API do Jira, sem saber nada da Pilha ([README](src-tauri/jira/README.md)) |
| `src-tauri/src/ia/` | Contrato `Ia`, modelo na nuvem (`claude.rs`, `gemini.rs`) e plano B sem modelo |
| `src-tauri/src/servico.rs` | Junta banco, canais e IA, sem conhecer a janela |
| `src-tauri/src/comandos.rs` | O que a tela pode chamar |
| `src/lib/pilha.ts` | Estado da tela |
| `src/componentes/` | Cartão e painéis |

Banco: `~/Library/Application Support/dev.dreamforge.pilha/pilha.db`. Chaves ficam no Keychain, nunca no banco.

Consumo do modelo: `~/Library/Logs/dev.dreamforge.pilha/uso-ia-AAAA-MM.csv`, um arquivo por mês, com tokens, duração e
resultado de cada chamada, inclusive as que falham. Não guarda o texto das mensagens.

## Conectar o Jira

1. Crie um token em <https://id.atlassian.com/manage-profile/security/api-tokens>. Com escopos: `read:jira-work`, `read:jira-user` e `write:jira-work`. Sem escopos também funciona.
2. Em Ajustes → Conectar o Jira, informe os sites, o e-mail e o token.

A partir daí as respostas saem de verdade, como comentário no ticket.

Teclado: → avança (responder, ajustar, enviar), ← volta ou arquiva, ↓ manda para o fim, Enter ajusta, ⌘Enter envia, ⌘Z desfaz.
