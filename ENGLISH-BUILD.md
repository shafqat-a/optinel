# Local English build of Navop 0.28.2

[Optinel](https://github.com/shafqat-a/optinel) was forked from [NavOps](https://github.com/feigeCode/navop).

The original local checkout preserves its English baseline on the `english` branch. For the current desktop launcher, rebuild instructions and rollback, see [the Apple-style fork](APPLE-UI.md).

The base revision is 2455989c5a2da23669ec95898bd70c68dbba3dec. This local build uses the full Navop feature set and the upstream lockfile. English is the default and the fallback for the core and Redis catalogs. The Linux launcher uses the existing Navop profile.

## Local installation

The previous English binary remains at `~/.local/opt/navop-english-0.28.2/navop`. It uses assets from `~/git/navop-english` and the original Cargo checkout. Keep both locations if you plan to restore it.

The historical build instructions are available via `git show english:ENGLISH-BUILD.md`. They describe the source machine. Use [the local restore procedure](APPLE-UI.md#restore-the-earlier-english-build) to switch the launcher on this laptop.
