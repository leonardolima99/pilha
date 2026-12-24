-- Uma conta por canal conectado. Senhas e tokens NUNCA ficam aqui: vão para o cofre do sistema.
CREATE TABLE contas (
    id              INTEGER PRIMARY KEY,
    canal           TEXT NOT NULL,
    nome            TEXT NOT NULL,
    exemplo         INTEGER NOT NULL DEFAULT 0,
    ativa           INTEGER NOT NULL DEFAULT 1,
    cursor          TEXT,               -- até onde o canal já foi lido
    sincronizada_em INTEGER,
    erro            TEXT,
    UNIQUE (canal, nome)
);

CREATE TABLE pessoas (
    id         INTEGER PRIMARY KEY,
    conta_id   INTEGER NOT NULL REFERENCES contas(id) ON DELETE CASCADE,
    externo_id TEXT NOT NULL,
    nome       TEXT NOT NULL,
    UNIQUE (conta_id, externo_id)
);

-- O cartão da pilha é a conversa, não a mensagem: três mensagens seguidas viram um cartão só.
CREATE TABLE conversas (
    id            INTEGER PRIMARY KEY,
    conta_id      INTEGER NOT NULL REFERENCES contas(id) ON DELETE CASCADE,
    externo_id    TEXT NOT NULL,
    lugar         TEXT NOT NULL,        -- #canal, chave do ticket, PR
    titulo        TEXT NOT NULL DEFAULT '',
    url           TEXT,
    motivo        TEXT NOT NULL,
    estado        TEXT NOT NULL DEFAULT 'aberta',
    posicao       INTEGER NOT NULL,     -- menor = mais à frente
    forcada       INTEGER NOT NULL DEFAULT 0,
    atualizada_em INTEGER NOT NULL,
    UNIQUE (conta_id, externo_id)
);
CREATE INDEX conversas_fila ON conversas (estado, posicao);

CREATE TABLE mensagens (
    id          INTEGER PRIMARY KEY,
    conversa_id INTEGER NOT NULL REFERENCES conversas(id) ON DELETE CASCADE,
    pessoa_id   INTEGER NOT NULL REFERENCES pessoas(id),
    externo_id  TEXT NOT NULL,
    minha       INTEGER NOT NULL DEFAULT 0,
    motivo      TEXT NOT NULL,
    texto       TEXT NOT NULL,
    criada_em   INTEGER NOT NULL,
    UNIQUE (conversa_id, externo_id)
);
CREATE INDEX mensagens_ordem ON mensagens (conversa_id, criada_em, id);

-- Resumo guardado: só é refeito quando chega mensagem nova ou muda a versão do pedido ao modelo.
CREATE TABLE resumos (
    conversa_id     INTEGER PRIMARY KEY REFERENCES conversas(id) ON DELETE CASCADE,
    ate_mensagem_id INTEGER NOT NULL,
    assunto         TEXT NOT NULL,
    pedido          TEXT NOT NULL,
    detalhe         TEXT NOT NULL,
    modelo          TEXT NOT NULL,
    versao          INTEGER NOT NULL,
    criado_em       INTEGER NOT NULL
);

CREATE TABLE rascunhos (
    conversa_id   INTEGER PRIMARY KEY REFERENCES conversas(id) ON DELETE CASCADE,
    texto         TEXT NOT NULL DEFAULT '',   -- o que você escreveu
    sugerido      TEXT NOT NULL DEFAULT '',   -- o que o modelo devolveu
    ajustado      TEXT NOT NULL DEFAULT '',   -- o que está na revisão, talvez editado
    revisando     INTEGER NOT NULL DEFAULT 0,
    aviso         TEXT NOT NULL DEFAULT '',
    atualizado_em INTEGER NOT NULL
);

-- Histórico de envio. Rascunho, sugestão e texto final lado a lado ensinam o seu jeito ao modelo.
CREATE TABLE respostas (
    id          INTEGER PRIMARY KEY,
    conversa_id INTEGER NOT NULL REFERENCES conversas(id) ON DELETE CASCADE,
    rascunho    TEXT NOT NULL,
    sugerido    TEXT NOT NULL,
    final       TEXT NOT NULL,
    estado      TEXT NOT NULL,          -- agendada, enviando, enviada, cancelada, falhou
    externo_id  TEXT,
    erro        TEXT,
    criada_em   INTEGER NOT NULL,
    enviada_em  INTEGER
);
CREATE INDEX respostas_estado ON respostas (estado, criada_em);

CREATE TABLE regras (
    id        INTEGER PRIMARY KEY,
    ordem     INTEGER NOT NULL,
    nome      TEXT NOT NULL,
    nota      TEXT NOT NULL DEFAULT '',
    motivo    TEXT,
    instrucao TEXT,
    ligada    INTEGER NOT NULL DEFAULT 1,
    expira_em INTEGER,
    CHECK ((motivo IS NULL) <> (instrucao IS NULL))
);
CREATE TABLE regra_decisoes (
    regra_id    INTEGER NOT NULL REFERENCES regras(id) ON DELETE CASCADE,
    conversa_id INTEGER NOT NULL REFERENCES conversas(id) ON DELETE CASCADE,
    efeito      TEXT NOT NULL,
    PRIMARY KEY (regra_id, conversa_id)
) WITHOUT ROWID;

INSERT INTO regras (ordem, nome, motivo, ligada) VALUES
    (1, 'Menções a mim', 'mencao', 1),
    (2, 'Mensagens diretas', 'direta', 1),
    (3, 'Respostas nas minhas conversas', 'resposta', 1),
    (4, 'Comentários nos meus tickets', 'ticket', 1),
    (5, 'Avisos automáticos', 'automatico', 0);

-- Consumo do modelo, para acompanhar custo e demora.
CREATE TABLE uso_ia (
    id             INTEGER PRIMARY KEY,
    quando         INTEGER NOT NULL,
    tarefa         TEXT NOT NULL,
    modelo         TEXT NOT NULL,
    tokens_entrada INTEGER NOT NULL,
    tokens_saida   INTEGER NOT NULL,
    duracao_ms     INTEGER NOT NULL
);

CREATE TABLE preferencias (
    chave TEXT PRIMARY KEY,
    valor TEXT NOT NULL
) WITHOUT ROWID;
