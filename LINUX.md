# Optinel for Ubuntu

[Optinel](https://github.com/shafqat-a/optinel) was forked from [NavOps](https://github.com/feigeCode/navop).

## Open Optinel

* **Installed app** — Open Optinel in the applications menu or run `optinel`. The desktop package uses your existing profile.
* **Portable app** — Extract the entire folder somewhere you can write to. Start `./optinel` from that folder. Keep `optinel.portable` next to the executable. Optinel creates `data/` there on first use. Treat this folder as private once you start saving connections.

Both packages target Ubuntu 26.04 on amd64. They use the system's graphics drivers and libraries. The portable archive starts with no saved connections. Neither package contains your VPN files, credentials or a copy of your connection library.

## Protect saved credentials

New secrets use Cascade v1. Use **Keychain → Security** to verify records and upgrade older ones after making a protected backup. The [vault guide](docs/vault-security.md) covers compatibility and recovery. Automatic unlock needs an unlocked Secret Service. The portable app also needs the OpenSSL 3 runtime.

## Connect to MikroTik

Choose **New Connection → MikroTik**. Use **REST · HTTPS** or **API-SSL** with a trusted certificate. For a private CA, choose **Certificate and WinBox → Browse**. You can select **Require VPN** and **Connect VPN** from the sign-in screen, save a local profile and open multiple routers in separate tabs. See the [MikroTik guide](docs/mikrotik.md) for the supported menus and the optional external WinBox shortcut.

## Use LastPass

Install LastPass CLI 1.6.2 or later, then run `lpass login you@example.com` with your email as the same Linux user who runs Optinel. In **Keychain → LastPass**, browse items or enter a numeric ID. See the [LastPass setup guide](docs/lastpass.md) for sign-in, supported paths and session controls.

## Use 1Password

The optional [1Password plugin](docs/onepassword.md) uses the separately installed 1Password desktop app and CLI 2. Enable system authentication under **Security** and CLI integration under **Developer** in 1Password. In Optinel, open **Keychain → 1Password** to link a login, password field or SSH key.

## Connect through a VPN

1. Open **VPNs** from the shield in the sidebar. Choose **New VPN** to define a profile or link a system connection.
2. Select **Connect** beside a linked VPN. NetworkManager handles sign-in and uses the saved system routes. **Disconnect** also affects other apps using this VPN.
3. Open an SSH or RDP connection. Pick **Ask every time** to choose one of your VPNs per session, or **Require VPN** to restrict it to one profile.
4. Check the VPN name on the tab. You can open the same host through another tunnel in a second tab. Use **VPNs → Remote connections** to find or end a specific session.

Routed connections need NetworkManager, Python 3, PyGObject, the NetworkManager bindings, iproute2 and the appropriate VPN provider. The installer leaves system network settings unchanged.

RDP also needs bubblewrap and the RDP extension. The portable app keeps its own extensions. On first use, choose **Download and install** when Optinel prompts for the remote desktop plugin, or install it from **Extensions** before opening the connection.

If you move a portable folder, keep the entire `data/` directory with the app. Imported VPN profiles still refer to the original configuration and certificate paths. Import the profile again if those files moved.

See the [VPN guide](docs/vpn.md) for provider packages, sign-in options, screenshots and troubleshooting. The [interactive preview](docs/design/vpn/preview.html) runs locally.

## Verify a download

Run `sha256sum --check Optinel-VERSION-REVISION.sha256` in the directory containing both archives, the Debian package and the checksum file. Use the actual checksum filename from the export. This checks for changed or incomplete files.

The bundled notices are in `NOTICE`, `LICENSE-APACHE`, `NAVOP_LICENSE` and `OpenSans-OFL.txt`. The installed copies are under `/usr/share/doc/optinel/`.
