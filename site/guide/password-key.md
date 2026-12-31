# Password encryption key

Remembered passwords are encrypted in `secrets.json`. The key that opens them is in `secret.key`, in the same folder. You can move the key to the system keychain, so a copy of the folder is not enough to read the passwords.

![Saved passwords in Options → General](./assets/en/settings.png)

Open **Options → General → Saved passwords** and turn on **Keep the encryption key in the system keychain**. The key moves to macOS Keychain, Windows Credential Manager or the Linux Secret Service. The switch applies immediately, and turning it off moves the key back.

## Before you turn it on

- Passwords then open only for your user on this computer. Turn the switch off before you copy the data directory to another one.
- On macOS the keychain can ask again after an app update, and once for the [MCP server](./mcp.md). Choose **Always Allow**.
- If the system refuses access, DeBe says so and leaves the saved passwords as they are.
- A folder set with `RUSTGRID_CONFIG_DIR` always keeps the key in the file.
