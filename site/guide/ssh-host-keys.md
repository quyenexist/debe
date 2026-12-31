# SSH host keys

When a connection goes through SSH, DeBe checks that it reached the right server before it sends a password or private key.

## The first connection

The **Unknown SSH Server** dialog shows the server and its key fingerprint.

1. Ask the server's administrator for the fingerprint and compare it.
2. If they match, click **Trust and Connect**.

DeBe remembers the key and does not ask again for that server.

## When the key changes

**SSH Server Key Has Changed** shows the key you trusted next to the key offered now. Either the server was reinstalled or someone is intercepting the connection. DeBe stays disconnected until you decide.

1. Check the new key with the administrator.
2. Tick **I have verified the new key with the server's administrator**.
3. Click **Replace Key and Connect**.

If you cannot verify the key, cancel. No password or key has been sent.

## Good to know

- Every SSH server in a tunnel chain is checked, not only the first.
- Trusted keys are stored in `ssh-hosts.json` in the data directory. DeBe does not read `~/.ssh/known_hosts`.
- The [MCP server](./mcp.md) cannot ask you, so it refuses SSH servers you have not trusted. Connect once in DeBe first.
