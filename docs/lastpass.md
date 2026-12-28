# Use LastPass in Optinel

[Optinel](https://github.com/shafqat-a/optinel) was forked from [NavOps](https://github.com/feigeCode/navop).

Link an item once in **Keychain → LastPass**. When you connect, Optinel shows the destination, any selected VPN and the name of the link. Approve that request to read the current password for this connection.

![Optinel verifying an example LastPass login](apple-ui/optinel-lastpass.png)

## Sign in on Linux

1. Install [LastPass CLI](https://github.com/lastpass/lastpass-cli#readme) **1.6.2 or later**. Check with `lpass --version`. [LastPass requires this version](https://status.lastpass.com/incidents/83022eda-42d5-46e6-ac89-300c261b3308) even when a distribution still offers an earlier build.
2. Open a terminal as the same desktop user who runs Optinel. Run `lpass login you@example.com` with your account email. Complete the CLI’s sign-in and any required verification. Check the active account with `lpass status`. Keep your master password in LastPass. Optinel never asks for it.
3. Open **Keychain** from the key icon. Choose **LastPass**. Set or unlock your local Optinel master key when prompted. This key protects the link on this device.

The plugin looks for a regular executable in `~/.local/bin/lpass` that is writable only by its owner, then checks `/usr/local/bin/lpass`, `/usr/bin/lpass` and `/opt/homebrew/bin/lpass`. It uses the normal local CLI session. Optinel isolates the CLI from saved aliases and environment overrides. Custom `LPASS_HOME` locations, password helpers, clipboard filling and a separate Windows or WSL session are unsupported. A portable copy needs a CLI installation on each computer.

## Link an item

* **Browse** lists item names and numeric IDs. Select the matching item to fill in the account email and item ID. Search by name or ID to distinguish duplicate titles. You can also enter the email and numeric ID directly.
* **Keychain name** is a visible label. Change the suggested name if the title is sensitive.
* **Login** supplies the item’s username and password. **Password only** uses a username you enter in Optinel. Choose this for a VPN secret.
* **Test link** reads the selected fields and discards the result. **Add link** saves only the link. Editing or removing it changes Optinel’s local Keychain and leaves the LastPass item alone.

## Use the link

| Connection | How to use LastPass |
| --- | --- |
| SSH or SFTP | Select the linked item in **Keychain** and use password authentication. |
| RDP or VNC | Select a linked login or password in the desktop form. |
| [VPN](vpn.md) | Set the authentication source to **Keychain**. Select a link for each secret. Set the VPN username in its profile. VPNs request only the password field. |

The VPN and its destination can use different providers. For example, choose a LastPass password for the VPN and a [1Password SSH key](onepassword.md) for the server. Approve each step separately. A restored tab waits for an explicit reconnect.

## Manage access

**Pause plugin** blocks new LastPass requests independently of 1Password. Active sessions continue. Use **Resume plugin** to enable reads again. To end the CLI session itself, use `lpass logout` in the terminal. See the [CLI manual](https://lastpass.github.io/lastpass-cli/lpass.1.html) for session and cache behavior.

**CLI installed** means Optinel found the executable. If the CLI session expired, sign in again. If you switched accounts, return to the linked account or edit the link. If the item was deleted and recreated, use **Browse** to select its new ID. An item requiring a second master-password prompt will fail closed. Leave the item’s policy in place and sign in through an approved alternative.

Optinel stores a locally encrypted account and item reference. Its label and sign-in type are visible in Keychain. It excludes links from regular Keychain exports and sync. Resolved fields stay in memory for the requested connection. LastPass CLI maintains its own agent, local cache and access history independently. This plugin supports single-line login and password fields. It does not supply SSH private keys, one-time codes, attachments or background automation.
