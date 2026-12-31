# Password encryption key

Saved passwords are encrypted in `secrets.json`. By default the key is next to it in `secret.key`. **Keep the encryption key in the system keychain**, under **Options → General → Storage location**, moves the key to macOS Keychain, Windows Credential Manager or the Linux Secret Service, and `secret.key` then only names the entry.

- The switch applies immediately. Turning it off writes the key back to `secret.key`.
- Saved passwords then open only for the same user on the same computer. A copied data directory needs the key back in the file first.
- On macOS the keychain ties access to the exact build of the app, so it can ask again after an update, and once for the MCP server. Choose **Always Allow**.
- If access is refused, DeBe reports it and leaves the saved passwords unchanged.
- A directory set with `RUSTGRID_CONFIG_DIR` keeps the key in the file.
