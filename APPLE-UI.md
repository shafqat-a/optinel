# Optinel for this laptop

[Optinel](https://github.com/shafqat-a/optinel) was forked from [NavOps](https://github.com/feigeCode/navop).

The public `optinel` branch starts at upstream version 0.28.2. To review the fork, run `git diff 2455989c..HEAD` from a full clone. The original development checkout also keeps the private `apple-ui` and `english` branches.

Open **New Gen Apps → Optinel** or run `~/.local/bin/optinel`. The launcher points at `~/.local/opt/optinel-0.28.2/optinel`. The `origin` remote points to the public Optinel fork. The `upstream` remote points to the original project.

[About and GitHub links](docs/apple-ui/optinel-about.png) · [Light workspace](docs/apple-ui/light.png) · [Dark workspace](docs/apple-ui/dark.png) · [Compact window](docs/apple-ui/optinel-compact.png) · [VPN connections](docs/apple-ui/optinel-multi.png) · [Using VPNs](docs/vpn.md) · [Database toolbar](docs/apple-ui/database.png) · [Edition dependencies](docs/design/optinel-product-dependency-graph.md)

## What changed

The built-in Optinel Light and Optinel Dark themes use neutral surfaces, a blue selection, softer corners and higher contrast. The workspace groups recent connections, open sessions and tips. The four quick actions wrap in pairs. In compact windows the sidebar toggle opens a temporary drawer, leaving the wide-window preference intact. Press Escape or click outside the drawer to dismiss it.

The interface defaults to [Open Sans 3.003](https://github.com/googlefonts/opensans/tree/6cbc400d4855abee59d85c4ed871d510399bce7b/fonts/ttf). Optinel uses the installed family when available and includes the regular, semibold and bold faces with their italics for systems that lack it. See the [font license](crates/core/assets/open-sans/OFL.txt). Existing font preferences are preserved. To change the interface font, open **Settings → General → Font**. The terminal, SQL editor, table previews and Markdown code keep their separate monospace settings.

The interface size now describes the text on standard buttons, tabs, inputs and rows. At 100% zoom, the 14 px Open Sans default gives this scale.

| Where you see it | Logical size |
| --- | ---: |
| Paths, counts and toolbar captions | 12 px |
| Controls, connection names and body text | 14 px |
| Section headings | 16 px |
| Page headings | 20 px |

GPUI uses 0.875 rem for a standard control, so Optinel sets the default rem to 16 logical pixels. The interface font preference and zoom scale these sizes together. KDE applies its own display scaling separately.

In a narrow connection tree, hover a row to see its full name and type. Widening the tree restores the type badge. Database commands show their labels when there is room. In tighter spaces the same buttons keep their icons, tooltips and accessibility labels.

On Linux the three buttons in the top left close, minimize and maximize or restore the window. Hover over the group to see each symbol. The close button uses Optinel's existing close policy. Optinel opens an existing Navop profile in place. New installations get their own Optinel profile. Existing custom themes remain available.

## Rebuild on the laptop

The development dependencies and Rust 1.97.0 are installed locally. The dedicated Cargo cache keeps the previous English build's icon files independent. Both icon sets are embedded in this build. The installed executable can run independently of the checkout and Cargo cache.

```bash
cd ~/git/optinel
git submodule update --init --recursive
export CARGO_HOME="$HOME/.cache/optinel-apple/cargo"
cargo +1.97.0 --config .cargo/english.toml build --locked -p optinel -j 3
```

For a local update, quit Optinel and replace just the fork's executable. These steps leave the English executable intact.

```bash
cd ~/git/optinel
app="$HOME/.local/opt/optinel-0.28.2"
install -m 644 crates/core/assets/open-sans/OFL.txt "$app/OpenSans-OFL.txt"
install -m 755 -s target/debug/optinel "$app/optinel.new"
mv -Tf "$app/optinel.new" "$app/optinel"
```

## Export for Ubuntu

The local export targets Ubuntu 26.04 amd64. Install the desktop build prerequisites above and ensure `git`, Rust 1.97.0, `dpkg-dev` and `desktop-file-utils` are available. Allow space for a release build and a temporary copy of each archive.

```bash
cd ~/git/optinel
git submodule update --init --recursive
export CARGO_HOME="$HOME/.cache/optinel-apple/cargo"
./scripts/export-linux.sh
```

The script exports the current commit and its recorded extensions revision to `~/Downloads/Optinel`. To use another folder, run `./scripts/export-linux.sh /path/to/folder`. Uncommitted edits, local profiles and development configuration stay out of the source archive. It builds with a clean environment and three Cargo jobs by default. Use `CARGO_BUILD_JOBS=2` on a memory-constrained computer. The script leaves existing files untouched. Choose a new output directory to rebuild the same commit.

| File | Use |
| --- | --- |
| `optinel_…_amd64.deb` | Open it in the Ubuntu package installer. The desktop launcher starts the installed app. |
| `Optinel-…-linux-amd64-portable.tar.gz` | Extract it to a writable folder and launch `optinel`. Keep `optinel.portable` beside it to store the app data under `data/`. |
| `Optinel-…-source.tar.gz` | Inspect or rebuild the matching source with the pinned extensions included. |
| `Optinel-….sha256` | Run `sha256sum --check` with this file in the export directory to check all three artifacts. |

The export checks both binaries, the launcher, licenses and guide before publishing files locally. The [VPN guide](docs/vpn.md) lists optional providers and required network tools. The installer leaves system VPN settings untouched. Remote desktops use a separately installed RDP provider. Both builds need a suitable graphics driver and the system libraries for the build machine's Ubuntu release.

## Verification

The test script runs the relevant core, desktop, terminal and database tests on x86-64 Linux. It builds with Cargo and starts each test executable inside a private session with a temporary home directory, no network and a read-only checkout. This keeps the test settings and sample connections separate from your own. The tests enable GPUI’s accessibility tree in that session to check that a dialog has only one focus target. The script uses Bubblewrap, Xvfb, xauth and dbus-run-session.

```bash
cd ~/git/optinel
./scripts/test-apple-ui.sh
```

The screenshots use the built-in SQLite demo and a temporary profile. For a visual check, compare the previews above in both modes. Resize the window to see the four shortcuts wrap into two rows. On a narrower window, open the connection drawer, dismiss it, then widen the window to check the saved sidebar preference.

## Compatibility

The old checkout path and command are symbolic links to Optinel. The earlier executables are still under `~/.local/opt/`. Quit the current app before running a previous version against the same profile. Older versions cannot enforce VPN rules.
