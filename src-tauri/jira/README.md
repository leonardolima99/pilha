# jira

SDK próprio da API REST v3 do Jira Cloud. Não conhece a Pilha: quem traduz é `src/canais/jira.rs`.

| Arquivo | Mexa aqui quando |
|---|---|
| `src/rotas.rs` | um endereço ou a versão da API mudar |
| `src/tipos.rs` | um campo mudar de nome ou de formato |
| `src/adf.rs` | o formato dos textos (ADF) ganhar um bloco novo |
| `src/cliente.rs` | mudar autenticação, paginação, limite de uso ou erros |
| `tests/respostas/` | para guardar um exemplo do formato novo |

Ao atualizar: troque o exemplo em `tests/respostas/`, rode `cargo test -p jira` e corrija o que falhar.

Referência: <https://developer.atlassian.com/cloud/jira/platform/swagger-v3.v3.json> (conferida em 2026-12-23).

Permissões do token com escopos: `read:jira-work`, `read:jira-user` e `write:jira-work`.
