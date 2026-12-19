-- Schema 0031: MCP URL secret references.

CREATE TABLE mcp_server_url_secrets (
    server_id  TEXT NOT NULL REFERENCES mcp_servers (id) ON DELETE CASCADE,
    name       TEXT NOT NULL,
    secret_ref TEXT NOT NULL,
    PRIMARY KEY (server_id, name)
) STRICT;
