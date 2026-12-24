-- A resposta menciona quem escreveu, a menos que você tire. A pessoa fica gravada no envio: sai quem você viu na tela.
ALTER TABLE rascunhos ADD COLUMN sem_mencao INTEGER NOT NULL DEFAULT 0;
ALTER TABLE respostas ADD COLUMN mencao_externo_id TEXT;
ALTER TABLE respostas ADD COLUMN mencao_nome TEXT;
