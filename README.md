# Pilha

App de mesa para responder comentários do Jira um de cada vez.

![Tela principal: cinco mensagens empilhadas, com a da frente aberta para responder](docs/pilha.png)

Cada cartão mostra quem escreveu, em qual ticket e um resumo do que a pessoa pediu. O comentário original abre com um clique. O que não foi dirigido a você fica em outra lista, fora da pilha.

*Os prints usam dados fictícios.*

## Como uma resposta sai

1. Você escreve do seu jeito, com abreviação e tudo.
2. Um modelo corrige o texto.
3. Você lê a versão ajustada, edita se quiser, ou fica com a sua.
4. Ao enviar, há 6 segundos para desfazer. Depois disso ela vira comentário no ticket, em seu nome.

![Tela de revisão: o texto escrito em cima e a versão ajustada embaixo](docs/revisao.png)

## O que mais ele faz

- **Filtro:** você diz em uma frase o que deve entrar na pilha, e ela vira uma regra que dá para desligar ou apagar.
- **Ignorados:** tickets e etiquetas que nunca devem aparecer.
- **Arquivadas e respondidas:** as duas listas abrem pelos contadores da tela principal. Uma conversa arquivada volta para a pilha quando alguém comenta de novo.
- **Menção:** a resposta marca quem escreveu. Dá para tirar a marcação antes de enviar.

![Lista de respondidas, com a pergunta e a resposta enviada](docs/respondidas.png)

## Instalar

Só foi testado no macOS. Precisa de Node, pnpm, Rust e das ferramentas de linha de comando do Xcode.

```bash
pnpm install
pnpm tauri:build
```

O app sai em `src-tauri/target/release/bundle/macos/Pilha.app`.

Se houver um certificado Apple Development no Mac, o build assina com ele, e o Keychain reconhece as versões novas. Sem o certificado o app funciona, mas o macOS pede a senha a cada versão.

## Configurar

**Jira.** Crie um token em <https://id.atlassian.com/manage-profile/security/api-tokens> e cole em Ajustes, junto com o site e o e-mail. Se o token tiver escopos, use `read:jira-work`, `read:jira-user` e `write:jira-work`.

**Modelo.** Cole uma chave de API em Ajustes. A tela diz quais são aceitas. Sem chave, a Pilha não resume as mensagens e corrige só abreviações e pontuação.

Antes de conectar o Jira, o app abre com mensagens de exemplo.

## Atalhos

| Tecla | Ação |
|---|---|
| → | Responder, ajustar, enviar |
| ← | Arquivar ou voltar |
| ↓ | Mandar para o fim da pilha |
| Enter | Ajustar o texto |
| ⌘Enter | Enviar |
| ⌘Z | Desfazer |

## Seus dados

| O quê | Onde fica |
|---|---|
| Mensagens, resumos e rascunhos | `~/Library/Application Support/dev.dreamforge.pilha/pilha.db` |
| Token do Jira e chave do modelo | Keychain do macOS |
| Consumo do modelo, por mês | `~/Library/Logs/dev.dreamforge.pilha/uso-ia-AAAA-MM.csv` |

Com uma chave configurada, as conversas da pilha são enviadas ao provedor do modelo para resumir e ajustar. O arquivo de consumo guarda tokens, duração e resultado de cada chamada, sem o texto das mensagens.

## Desenvolver

Tauri 2, Rust, SQLite, Vue 3 e TypeScript.

```bash
pnpm tauri:dev
pnpm test:rust
```

| Pasta | Papel |
|---|---|
| `src-tauri/src/dominio.rs` | Tipos e a regra que decide o que entra na pilha |
| `src-tauri/src/dados/` | Banco: migrações, fila, rascunhos, envio e regras |
| `src-tauri/src/canais/` | Contrato `Canal` e um arquivo por serviço |
| `src-tauri/jira/` | SDK da API do Jira, independente do app ([README](src-tauri/jira/README.md)) |
| `src-tauri/src/ia/` | Contrato `Ia`, provedores e a correção sem modelo |
| `src-tauri/src/servico.rs` | Junta banco, canais e modelo |
| `src-tauri/src/comandos.rs` | O que a tela pode chamar |
| `src/lib/pilha.ts` | Estado da tela |
| `src/componentes/` | Cartão e painéis |

Hoje o Jira é o único canal. Para acrescentar outro, crie um arquivo em `canais/` que implemente `Canal`.

## Licença

[MIT](LICENSE)
