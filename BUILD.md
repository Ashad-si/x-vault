# Build X Vault for Windows

## Prerequisites (Windows 10/11, 64-bit)

1. **Rust** — install from https://rustup.rs (stable channel). Verify:
   ```powershell
   rustc --version
   cargo --version
   ```
2. **Node.js 20+** — https://nodejs.org (LTS). Verify with `node --version`.
3. **Tauri Windows prerequisites** — WebView2 (ships with Windows 11 and
   recent Windows 10) and the Microsoft C++ Build Tools:
   https://v2.tauri.app/start/prerequisites/#windows
   (Visual Studio 2022 Build Tools, "Desktop development with C++" workload.)
4. **Tauri CLI** (installed as a dev dependency, no global install needed).

## First build

```powershell
cd x-vault
npm install

# Generate the app icons from the logo mark (one-time):
npx tauri icon src-tauri/icons/icon.png

# Development run (hot reload):
npm run dev

# Release build + NSIS installer:
npm run build
```

The installer lands in:

```
src-tauri/target/release/bundle/nsis/X Vault_0.2.0_x64-setup.exe
```

## Releasing an update (GitHub)

See **README.md § "Releasing an update (GitHub)"**. Short version:

1. Replace `YOUR_GITHUB_USERNAME` in `src-tauri/tauri.conf.json`
   (`plugins.updater.endpoints[0]`) with your GitHub username.
2. Add the contents of `.tauri-signing-key` (project root, gitignored)
   as a GitHub secret named `TAURI_SIGNING_PRIVATE_KEY`.
3. Bump the version in `src-tauri/Cargo.toml`, `src-tauri/
   tauri.conf.json`, and `package.json`.
4. Tag the release and build with `tauri-apps/tauri-action`, which
   generates `latest.json` and the `.sig` files. Users then update from
   Settings → Updates → Check for updates.

To sign updater artifacts in a local build, set
`TAURI_SIGNING_PRIVATE_KEY` to the path (or contents) of
`.tauri-signing-key` before running `npm run build`.

## Frontend-only check (no Rust)

```powershell
npm install
npm run dev:frontend   # http://127.0.0.1:1420, mock data
npm run build:frontend # production bundle into dist/
npm run check          # svelte-check type checking
```

## Rust tests

```powershell
cd src-tauri
cargo test
```

Tests cover the catalog module (bundled catalog parses, bad magnets /
zero sizes / missing licenses / duplicate ids are rejected) and the
library module (insert, upsert without losing playtime, playtime
accumulation, removal), plus settings round-trips and the mock torrent
engine.

## Troubleshooting

- **"Command not found" from the frontend:** every command must be in
  `generate_handler!` in `src-tauri/src/lib.rs`. All 19 commands are
  registered there.
- **White screen:** the dev URL must match `tauri.conf.json`
  (`http://127.0.0.1:1420`) and `npm run dev:frontend` must be running.
- **Permission denied:** capabilities live in
  `src-tauri/capabilities/default.json` (core, window controls, event
  listening, updater, dialog). Add new permissions there, never in code.
- **librqbit API:** `torrent.rs` targets librqbit 9
  (`Session::new_with_opts`, `AddTorrent::from_url`,
  `TorrentIdOrHash`); `Cargo.toml` pins librqbit 9. The trait boundary
  keeps any future API fix to that one file.
