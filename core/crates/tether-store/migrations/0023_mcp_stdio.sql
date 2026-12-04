-- Schema 0023: MCP stdio server commands and secret-backed environment names.

ALTER TABLE mcp_servers ADD COLUMN transport TEXT NOT NULL DEFAULT 'http'
    CHECK (transport IN ('http', 'stdio'));
ALTER TABLE mcp_servers ADD COLUMN command TEXT;
ALTER TABLE mcp_servers ADD COLUMN args_json TEXT;

CREATE TABLE mcp_server_env (
    server_id TEXT NOT NULL REFERENCES mcp_servers (id) ON DELETE CASCADE,
    env_name  TEXT NOT NULL,
    secret_ref TEXT NOT NULL,
    PRIMARY KEY (server_id, env_name)
) STRICT;
