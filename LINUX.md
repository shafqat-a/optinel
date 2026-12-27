# Optinel for Ubuntu

[Optinel](https://github.com/shafqat-a/optinel) was forked from [NavOps](https://github.com/feigeCode/navop).

## Open Optinel

* **Installed app** — Open Optinel in the applications menu or run `optinel`. The desktop package uses your existing profile.
* **Portable app** — Extract the entire folder somewhere you can write to. Start `./optinel` from that folder. Keep `optinel.portable` next to the executable. Optinel creates `data/` there on first use. Treat this folder as private once you start saving connections.

Both packages target Ubuntu 26.04 on amd64. They use the system's graphics drivers and libraries. The portable archive starts with no saved connections. Neither package contains your VPN files, credentials or a copy of your connection library.

## Connect through a VPN

1. Open **VPNs** from the shield in the sidebar. Choose **New VPN** to define a profile or link a system connection.
2. Open an SSH or RDP connection. Pick **Ask every time** to choose one of your VPNs per session, or **Require VPN** to restrict it to one profile.
3. Check the VPN name on the tab. You can open the same host through another tunnel in a second tab. Use **VPNs → Remote connections** to find or end a specific session.

Routed connections need NetworkManager, Python 3, PyGObject and the appropriate network provider. RDP also requires the RDP extension and bubblewrap. The installer leaves system network settings unchanged.

See the [VPN guide](docs/vpn.md) for provider packages, sign-in options, screenshots and troubleshooting. The [interactive preview](docs/design/vpn/preview.html) runs locally.

## Verify a download

Run `sha256sum --check Optinel-VERSION-REVISION.sha256` in the directory containing both archives, the Debian package and the checksum file. Use the actual checksum filename from the export. This checks for changed or incomplete files.

The bundled notices are in `NOTICE`, `LICENSE-APACHE`, `NAVOP_LICENSE` and `OpenSans-OFL.txt`. The installed copies are under `/usr/share/doc/optinel/`.
