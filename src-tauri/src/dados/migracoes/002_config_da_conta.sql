-- O que o canal precisa para reconectar, em JSON (e-mail, endereço, quem sou eu). Nunca o token.
ALTER TABLE contas ADD COLUMN config TEXT NOT NULL DEFAULT '{}';
