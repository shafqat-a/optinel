# Use 1Password in Optinel

[Optinel](https://github.com/shafqat-a/optinel) was forked from [NavOps](https://github.com/feigeCode/navop).

The bundled 1Password plugin lets you use a vault item for an SSH, SFTP, RDP, VNC or VPN connection. You choose the item once. Optinel asks before reading the selected fields for a new connection. Changing a password in 1Password takes effect the next time you connect.

![Optinel verifying an example SSH login from 1Password](apple-ui/optinel-1password.png)

## Set up on Ubuntu

1. Install [1Password for Linux](https://1password.com/downloads/linux/) and [1Password CLI 2](https://www.1password.dev/cli/get-started). The CLI is a separate package called `1password-cli`. Use its official installer. Optinel looks for `/usr/bin/op` and then `/usr/local/bin/op`.
2. Unlock the 1Password desktop app. In **Settings → Security**, enable **Unlock using system authentication**. In **Settings → Developer**, enable **Integrate with 1Password CLI**. A desktop authentication agent must be running. See [1Password’s setup guide](https://www.1password.dev/cli/app-integration).
3. Open **Keychain** from the key icon in Optinel’s sidebar. Choose **1Password** and set or unlock your Optinel master key if prompted.

For a one-time launch directly into Keychain, run `OPTINEL_OPEN_KEYCHAIN=1 optinel` when Optinel is closed. This keeps your usual startup page and does not request any secrets.

**CLI installed** means the executable is present. Only a successful field read verifies access to a particular item. The plugin works with the desktop app’s sign-in flow. You never enter your 1Password account password in Optinel.

## Link an item

1. If you have several accounts, enter the account ID or sign-in address, such as `company.1password.com`. Leave **Account** empty to let the CLI use its default.
2. Choose **Browse**, select a vault, then search by name or ID. The short ID at the right helps distinguish identical titles. Select an item. Optinel uses stable vault and item IDs so renaming the item does not break the link.
3. Alternatively, paste a [secret reference](https://www.1password.dev/cli/secret-reference-syntax) directly into **Field reference**. Use a field such as `op://Work/Server/password` or `op://Work/Server/Network/VPN password`. For names with special characters use the IDs. Never paste a password or private key here.
4. Choose a **Keychain name**. This is a local, visible label. Change the suggested name if the item title is sensitive.
5. Choose the sign-in type. **Test link** is optional. It requests only the selected fields and discards the results. **Add link** saves the encrypted reference without reading those fields.

| Sign-in type | Fields requested | Where to use it |
| --- | --- | --- |
| Login | The item’s standard username and the chosen password field | SSH, SFTP or remote desktop |
| Password only | The selected field | Manual username, VPN password, pre-shared key or WireGuard private key |
| SSH key | The private key field in OpenSSH format | SSH or SFTP with a username in Optinel |

For nonstandard usernames, use **Password only** and enter the username in the connection. For a 1Password SSH Key item, enter the plain field reference ending in `/private key`. Optinel requests OpenSSH format and checks that the key can be used without a separate passphrase. Key material is passed in memory to the SSH transport. Forwarding that key to another machine is disabled.

## Connect and manage access

* **SSH and SFTP** — Choose the linked **1Password** entry in the SSH form’s **Keychain** menu. It sets the authentication method. For **Password only** and **SSH key** links, enter the username in the connection.
* **RDP and VNC** — Choose a linked login or password in the desktop form. A port-only reachability test has no need for the desktop password.
* **VPN** — Choose **Keychain** as the authentication source and select a link for each password field. VPNs read only the password field, even for a Login link. Set the VPN username in its profile. [VPN routing](vpn.md) is independent of the destination login.
* **Review the destination** — Check the link, address, port and any selected VPN or intermediary before choosing **Use 1Password**. Complete the desktop app’s prompt if requested. Cancel to stop the request. A changed or removed link, a locked Keychain or a failed read blocks the login.
* **Pause** — Use **Keychain → 1Password → Pause plugin** to block new reads. Choose **Resume plugin** to allow them again. Open sessions continue running. Pausing does not lock 1Password or clear an already connected session.
* **Edit or remove** — Use the pencil to change the reference or name. Create a new link to change its type. Reassign any connections or VPN profiles that still need the entry before deleting it. Changes affect only the Optinel link. They never alter the item in your vault.

## Local data and limits

The local Keychain holds the label, field type, random link identity and encrypted reference. Saved connections keep an opaque reference. Actual login fields are supplied to the connection in memory and may remain there while it is active. The plugin requests no CLI cache, does not write secret values to files or the clipboard and excludes links from ordinary Keychain sync and export. Protect your profile directory and backups, including portable data. When moving exported connections to another computer, create and select local links there.

The integration uses the official [CLI field reader](https://www.1password.dev/cli/reference/commands/read). Vault browsing requests item summaries in the chosen vault. It never bulk-imports passwords. The plugin does not accept arbitrary commands, service account tokens, interactive shell sessions or password files. It does not supply database, proxy or jump-host credentials, one-time codes or passwords to background automation. Restored SSH, SFTP, RDP and VNC tabs wait for you to reconnect before asking for a new login.

If a request fails, check the desktop app, the selected account and the field reference. **Test link** helps distinguish field access from a network or remote login problem. If the app cannot find the CLI, install it on the computer where Optinel runs, including when using a portable copy.
