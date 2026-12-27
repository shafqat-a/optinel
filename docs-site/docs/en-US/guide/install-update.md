# Install and update

> This fork is built locally. The filenames below describe the Optinel packaging scripts. Public download links, Scoop and Flatpak refer to upstream distributions. This local build is updated from source and reuses your existing profile on upgrade.

Optinel is a desktop workspace built natively with Rust and GPUI. Installers cover macOS, Windows, and Linux. This page covers package selection, download verification, first launch, portable use, in-app updates, and how to keep or remove data when uninstalling.

The same source also builds two narrower editions: **Optinel Shell** (SSH, terminals, and remote desktop) and **Optinel Data** (databases and data browsing). They use the `optinel-shell-` / `optinel-data-` prefixes and fewer platform targets. Unless you specifically need only that subset, install Optinel. The steps below apply to the editions too; replace the app and executable names.

## Packages

Package naming:

```text
optinel-<version>-<label>.<ext>
```

`<label>` combines platform and architecture:

| Label | Meaning |
| --- | --- |
| `macos-arm64` | macOS on Apple Silicon |
| `macos-x64` | macOS on Intel |
| `windows-x64` | 64-bit Windows |
| `win32` | 32-bit Windows |
| `linux-x64` | 64-bit Linux |
| `linux-arm64` | Linux on ARM64 |

| Platform | Packages |
| --- | --- |
| macOS Apple Silicon | `optinel-<version>-macos-arm64.dmg`, `optinel-<version>-macos-arm64.tar.gz` |
| macOS Intel | `optinel-<version>-macos-x64.dmg`, `optinel-<version>-macos-x64.tar.gz` |
| Windows x64 | `optinel-<version>-windows-x64.msi`, `optinel-<version>-windows-x64.exe`, `optinel-<version>-windows-x64.zip`, `optinel-<version>-windows-x64-portable.zip` |
| Windows 32-bit | `optinel-<version>-win32.*` |
| Linux x64 | `optinel-<version>-linux-x64.tar.gz`, `optinel-<version>-linux-x64-portable.tar.gz`, `optinel_<version>_amd64.deb`, `optinel-<version>-1.x86_64.rpm`, `optinel_<version>_amd64.AppImage`, `optinel-<version>-linux-x64-gpu-stack.tar.gz` |
| Linux ARM64 | `optinel-<version>-linux-arm64.tar.gz`, `optinel-<version>-linux-arm64-portable.tar.gz`, `optinel_<version>_arm64.deb`, `optinel-<version>-1.aarch64.rpm`, `optinel_<version>_arm64.AppImage`, `optinel-<version>-linux-arm64-gpu-stack.tar.gz` |

Scoop and Flatpak are also available, described below. The current version number is shown on the [Download Center](https://navop.dev/en-US/extensions) or the Releases page; it is not hard-coded here.

## Upstream downloads (Navop)

Preferred sources:

- Download Center: [https://navop.dev/en-US/extensions](https://navop.dev/en-US/extensions)
- GitHub Releases: [https://github.com/feigeCode/navop/releases](https://github.com/feigeCode/navop/releases)
- CNB: [https://cnb.cool/navop-dev/navop/-/releases](https://cnb.cool/navop-dev/navop/-/releases)
- Cloudflare R2 mirror: `https://navop.pdyyds.cn/releases/<tag>/<file>`

Every release includes `sha256sums.txt`. Verify before installing:

```bash
# Linux
sha256sum -c sha256sums.txt

# macOS
shasum -a 256 -c sha256sums.txt
```

On Windows, compute `certutil -hashfile <file> SHA256` and compare it with the matching line in `sha256sums.txt`. Only verify the files you actually downloaded; do not mix checksum files from different versions.

## First launch

Choose the interface language, theme, and default start page. SSH, SFTP, network databases, and remote desktop need LAN or internet access; grant local-network, firewall, and keychain permissions according to the actual connection scope. The Notes directory, external editors, and custom fonts need the corresponding filesystem permissions.

Start with a test connection that contains no production credentials, and confirm DNS, proxy, firewall, and certificate chain behavior. Install connection importers, remote desktop providers, database extensions, or ACP agents from the extension marketplace when needed.

## macOS

1. Download the `.dmg` (recommended) or `.tar.gz`.
2. Open the `.dmg` and drag `Optinel.app` into `/Applications`.
3. If macOS says the app is damaged or cannot be opened after a network download, remove the quarantine attribute:

```bash
sudo xattr -rd com.apple.quarantine /Applications/Optinel.app
```

For a `.tar.gz`, extract it, move the `.app` to `/Applications`, and run the quarantine command if needed.

The first time you connect to a LAN device, macOS asks for Local Network permission. If you denied it earlier, allow Optinel again under **System Settings > Privacy & Security > Local Network**.

## Windows

- **Installer:** run the `.msi` or `optinel-<version>-windows-x64.exe`. The executable embeds and launches the same MSI flow. Both install per-user by default, create Start Menu and desktop shortcuts, use the normal Windows user data directory, and can remember the master key for automatic unlock; the default location does not require administrator rights.
- **Portable ZIP:** extract `optinel-<version>-windows-x64.zip` and run `optinel.exe`. It creates no shortcuts or file associations but still uses the normal Windows user data directory.
- **Portable-mode ZIP:** extract `...-portable.zip`; data goes into `data` next to the executable. Use this on a USB drive or in a controlled directory. Do not place the marker file next to a regular ZIP unless you intend to switch to portable mode.

If SmartScreen reports an unknown publisher, confirm the file came from an official source above and passed `sha256sums.txt` before continuing. 32-bit Windows uses the `win32` target.

## Linux

### Portable tar.gz

```bash
tar -xzf optinel-<version>-linux-x64.tar.gz
cd optinel-<version>-linux-x64
./optinel
```

`-portable.tar.gz` uses `<install dir>/data` as its data directory and writes nothing to your home directory.

### deb / rpm / AppImage

```bash
# Linux x64
sudo apt install ./optinel_<version>_amd64.deb
sudo dnf install ./optinel-<version>-1.x86_64.rpm
chmod +x optinel_<version>_amd64.AppImage
./optinel_<version>_amd64.AppImage

# Linux ARM64
sudo apt install ./optinel_<version>_arm64.deb
sudo dnf install ./optinel-<version>-1.aarch64.rpm
chmod +x optinel_<version>_arm64.AppImage
./optinel_<version>_arm64.AppImage
```

These three package formats ship for both the Linux x64 and ARM64 targets; the architecture suffix differs: x64 uses `amd64` (deb / AppImage) and `x86_64` (rpm), ARM64 uses `arm64` (deb / AppImage) and `aarch64` (rpm).

### GPU stack package

If startup fails with `Failed to create surface: Failed to create surface for any enabled backend`, the system is missing usable graphics backend libraries. GPU dependency packages exist for Linux x64 and arm64: `optinel-<version>-linux-x64-gpu-stack.tar.gz` and `optinel-<version>-linux-arm64-gpu-stack.tar.gz`. Extract the package and run its `install.sh`:

```bash
mkdir optinel-gpu-stack
tar -xzf optinel-<version>-linux-x64-gpu-stack.tar.gz -C optinel-gpu-stack
sudo optinel-gpu-stack/install.sh --dry-run   # inspect the dependencies first
sudo optinel-gpu-stack/install.sh
```

The script is incremental: SONAMEs the system can already resolve are skipped and host versions win; when usable EGL and DRI drivers exist, the whole Mesa renderer is skipped. `install.sh` supports `--dry-run`, `--force`, and `--uninstall`; it records installed files in `/usr/lib/optinel-gpu-stack/installed.tsv` and uninstalls only what it wrote. The package targets glibc 2.28 as its baseline.

## Scoop (Navop)

Scoop distributes the portable form, with `data` managed by Scoop:

```powershell
scoop bucket add extras
scoop install navop
```

Upgrade with `scoop update navop`. Scoop and MSI/EXE installs use different data directories; migrate `data` when switching. See the portable section for details.

## Flatpak (Navop)

```bash
flatpak --user remote-add --if-not-exists flatpark https://dl.flatpark.org/flatpark.flatpakrepo
flatpak --user install flatpark dev.navop.Navop
flatpak run dev.navop.Navop
```

The package is `dev.navop.Navop`; see [https://flatpark.org/apps/dev.navop.Navop/](https://flatpark.org/apps/dev.navop.Navop/). Flatpak runs in a sandbox, so SSH, database, SFTP, or remote desktop integration may need extra permissions.

## Portable mode

Place a marker file named `optinel.portable` next to the executable (contents may be empty), and the app writes configuration, state, and cache to `<install dir>/data`. You can also use environment variables or command-line flags:

```bash
OPTINEL_PORTABLE=1 ./optinel
OPTINEL_DATA_DIR=/path/to/data ./optinel
./optinel --portable
./optinel --data-dir /path/to/data
```

`OPTINEL_PORTABLE` accepts `1`, `true`, `yes`, and `on`. Data directory precedence: `--data-dir` > `--portable` > `OPTINEL_DATA_DIR` > `OPTINEL_PORTABLE` or marker file > normal user directory.

After first launch the portable layout looks like this:

```text
<install dir>/
├── optinel
├── optinel.portable
└── data/
    ├── config/
    ├── state/
    └── cache/
```

The directory must be writable; a read-only location causes startup to fail. Portable mode does not persist the master key by default, so it is requested on every launch. You can explicitly save an encrypted copy under `data/state/key_storage`, at the cost of weaker protection.

Portable builds register no file associations and support neither in-app updates nor automatic update checks. To upgrade, quit the app completely, extract the new version into a new directory, copy the old `data` directory over, confirm connections, extensions, and Notes, then remove the old directory. Back up `data` first and make sure two instances never write to the same data directory.

## Data directory and keychain

| Content | macOS | Linux | Windows |
| --- | --- | --- | --- |
| Config | `~/.config/optinel` | `~/.config/optinel` | `%APPDATA%\optinel` |
| Data | `~/Library/Application Support/optinel` | `~/.local/share/optinel` | `%APPDATA%\optinel` |
| Cache | `~/Library/Caches/optinel` | `~/.cache/optinel` | `%APPDATA%\optinel` |

Credentials live in the system keychain or credential store under the service name `com.navop.desktop`; the bundle id is `com.optinel.app`. Uninstalling usually leaves keychain entries and data directories behind; clean them up separately using the steps below.

If Optinel Shell or Optinel Data is also installed, each uses its own `optinel-shell` / `optinel-data` directory and keychain entry and never shares connection ciphertext with Optinel. Do not merge or copy these directories into one another.

## File associations and command line

Optinel registers `.db`, `.duckdb`, `.md`, and `.cast` file associations. Double-clicking these files opens them in Optinel. Portable mode registers no system associations; use an installed build when you need stable associations.

You can pass files directly on the command line:

```bash
optinel ./data.db
optinel ./notes.md
```

On Windows use `optinel.exe`. If the system still points associations at an older version, reinstall from the package or reselect Optinel under **Default apps**.

## In-app updates and rollback

Update this fork from source. It has no default public update feed. Close Optinel and back up your profile before replacing the binary. Older builds may lack VPN routing or support for newer data formats.

## Uninstall and keep data

Uninstalling does not delete connections, settings, or history. To remove everything, quit the app first, then delete the directories.

### macOS

Move `Optinel.app` to the Trash, then remove as needed:

```text
~/Library/Application Support/optinel
~/Library/Caches/optinel
~/.config/optinel
```

### Windows

Uninstall Optinel under **Settings > Apps**. The installer removes program files but keeps `%APPDATA%\optinel`; for a portable build, delete the extracted directory. Remove `%APPDATA%\optinel` separately for a full cleanup.

### Linux

For a portable build, delete the extracted directory. For deb/rpm installs, use the package manager:

```bash
sudo apt remove optinel
sudo dnf remove optinel
```

Delete the AppImage file directly. Then remove `~/.local/share/optinel`, `~/.config/optinel`, and `~/.cache/optinel` as needed.

## Post-install checklist

- [ ] The app name and icon are Optinel.
- [ ] The version in **Settings → About** matches your build.
- [ ] New installations use `optinel`. Upgrades may reuse an existing `navop` profile.
- [ ] File associations include `.db`, `.duckdb`, `.md`, and `.cast`.
- [ ] Public MCP uses the discovery name `navop` for compatibility with the upstream CLI.
- [ ] The default build shows local update instructions.
- [ ] You can create a test connection and **Test connection** succeeds.
