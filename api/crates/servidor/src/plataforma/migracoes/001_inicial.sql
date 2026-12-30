-- Esquema inicial. Só TEXT e BIGINT, para o mesmo SQL valer no SQLite e no PostgreSQL.
-- Datas: texto ISO-8601 em UTC. Dinheiro: texto decimal. Toda tabela de negócio tem empresa_id.

CREATE TABLE empresas (
    id TEXT PRIMARY KEY,
    nome TEXT NOT NULL,
    cnpj TEXT NOT NULL UNIQUE,
    criada_em TEXT NOT NULL
);

CREATE TABLE usuarios (
    id TEXT PRIMARY KEY,
    empresa_id TEXT NOT NULL REFERENCES empresas (id),
    nome TEXT NOT NULL,
    email TEXT NOT NULL UNIQUE,
    senha_hash TEXT NOT NULL,
    papel TEXT NOT NULL,
    criado_em TEXT NOT NULL
);

-- O cookie leva o token; o banco guarda só o SHA-256 dele. Vazou o banco, não vazou a sessão.
CREATE TABLE sessoes (
    token_hash TEXT PRIMARY KEY,
    usuario_id TEXT NOT NULL REFERENCES usuarios (id),
    criada_em TEXT NOT NULL,
    expira_em TEXT NOT NULL
);

-- A nota como chegou (xml) e já lida (dados, JSON do modelo do domínio).
-- O crédito NÃO é guardado: é calculado na hora pelo domínio, então corrigir
-- uma alíquota na tabela corrige todas as notas antigas de uma vez.
CREATE TABLE notas (
    id TEXT PRIMARY KEY,
    empresa_id TEXT NOT NULL REFERENCES empresas (id),
    chave TEXT NOT NULL,
    emitente_cnpj TEXT NOT NULL,
    emitente_nome TEXT NOT NULL,
    numero BIGINT NOT NULL,
    emitida_em TEXT NOT NULL,
    competencia TEXT NOT NULL,
    valor_total TEXT NOT NULL,
    dados TEXT NOT NULL,
    xml TEXT NOT NULL,
    arquivo TEXT NOT NULL,
    substituida_por TEXT,
    importada_em TEXT NOT NULL,
    importada_por TEXT NOT NULL REFERENCES usuarios (id),
    UNIQUE (empresa_id, chave)
);

CREATE INDEX notas_por_competencia ON notas (empresa_id, competencia);

-- A categoria que a empresa escolheu para um item (insumo, revenda, uso pessoal).
CREATE TABLE marcacoes (
    nota_id TEXT NOT NULL REFERENCES notas (id),
    item BIGINT NOT NULL,
    categoria TEXT NOT NULL,
    PRIMARY KEY (nota_id, item)
);

-- Um caso de pendência por nota com trava.
CREATE TABLE casos (
    id TEXT PRIMARY KEY,
    empresa_id TEXT NOT NULL REFERENCES empresas (id),
    nota_id TEXT NOT NULL UNIQUE REFERENCES notas (id),
    estado TEXT NOT NULL,
    aberto_em TEXT NOT NULL,
    cobrancas BIGINT NOT NULL,
    ultima_cobranca TEXT,
    encerrado_em TEXT,
    motivo_descarte TEXT,
    substituta_id TEXT REFERENCES notas (id)
);

CREATE INDEX casos_por_estado ON casos (empresa_id, estado);

-- Linha do tempo: quem fez o quê, quando.
CREATE TABLE eventos (
    id TEXT PRIMARY KEY,
    empresa_id TEXT NOT NULL REFERENCES empresas (id),
    em TEXT NOT NULL,
    usuario_id TEXT REFERENCES usuarios (id),
    tipo TEXT NOT NULL,
    alvo TEXT,
    detalhe TEXT NOT NULL
);

CREATE INDEX eventos_por_alvo ON eventos (empresa_id, alvo);
