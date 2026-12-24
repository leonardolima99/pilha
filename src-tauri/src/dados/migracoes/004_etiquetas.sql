-- Etiquetas do ticket, uma por linha. Com elas, o que você ignora sai e volta sem precisar buscar de novo.
ALTER TABLE conversas ADD COLUMN etiquetas TEXT NOT NULL DEFAULT '';
-- Lê a última semana mais uma vez para preencher as etiquetas. Mensagens repetidas são descartadas.
UPDATE contas SET cursor = NULL WHERE canal = 'jira' AND exemplo = 0;
