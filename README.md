# X Vault — Windows game downloader and launcher

A desktop launcher for free, legally redistributable games (open-source and
developer-approved titles). Browse a built-in catalog, click **Install**, and
the embedded BitTorrent engine or the direct (HTTP) downloader fetches the
game — no pasting magnet links. Launch installed games from the Library,
with playtime tracking. Updates ship through GitHub releases and install
in-app from Settings → Updates.

**Stack:** Rust + tokio + librqbit (torrent engine) + reqwest (HTTP
downloader) + rusqlite (library DB) · Svelte 5 + TypeScript + Tailwind ·
Tauri 2, frameless window with a custom titlebar · IPC via Tauri commands,
`download-progress` events ~once/second · in-app updates via
tauri-plugin-updater (GitHub releases).

## Project structure

```
x-vault/
├── public/
│   ├── logo.png            # Brand lockup (Ashad's logo)
│   └── catalog.json        # Bundled catalog (offline fallback)
├── src/                    # Svelte frontend
│   ├── lib/
│   │   ├── api.ts          # IPC wrappers (mock fallback in a plain browser)
│   │   ├── mock.ts         # Mock catalog/library/downloads + cover gradients
│   │   ├── store.ts        # Shared UI state
│   │   ├── types.ts
│   │   └── components/     # Titlebar, Sidebar, Topbar, HeroBanner,
│   │                       # FeaturedCarousel, GameCard, GameRow,
│   │                       # GameDetail, LibraryView, DownloadsView,
│   │                       # SettingsView, GameCover, Logo, Skeleton
│   ├── App.svelte          # Layout + Store (Discover/Browse/News) routing
│   ├── app.css             # Design tokens + animations (spec timings)
│   └── main.ts
├── src-tauri/
│   ├── src/
│   │   ├── main.rs         # Thin passthrough (all logic in lib.rs)
│   │   ├── lib.rs          # AppState, setup, progress emitter, playtime watcher
│   │   ├── commands.rs     # Tauri command layer (all commands registered)
│   │   ├── catalog.rs      # Fetch, cache, validate catalog JSON (+ tests)
│   │   ├── library.rs      # SQLite models: installed games, playtime (+ tests)
│   │   ├── launcher.rs     # Spawn/track processes, record playtime
│   │   ├── settings.rs     # Typed settings.json (+ tests)
│   │   ├── torrent.rs      # TorrentEngine trait + librqbit engine + mock
│   │   ├── downloader.rs   # HTTP downloader: streaming, Range resume,
│   │   │                   # zip extraction, silent installer runs (+ tests)
│   │   ├── tray.rs         # System tray (pause all / resume all / quit)
│   │   ├── tray.rs         # System tray (pause all / resume all / quit)
│   │   └── error.rs        # Structured, user-friendly errors
│   ├── capabilities/default.json
│   ├── tauri.conf.json     # Frameless window, NSIS installer
│   ├── Cargo.toml
│   └── icons/icon.png      # App icon (hexagon mark cropped from logo.png)
└── BUILD.md                # Windows build + installer steps
```

## Quick start (Windows)

See **BUILD.md** for the full steps. In short:

```powershell
npm install
npm run dev        # Tauri dev: frontend on http://127.0.0.1:1420
npm run build      # Produces the NSIS installer in src-tauri/target/release/bundle/nsis/
```

Frontend-only UI preview (no Rust needed):

```powershell
npm install
npm run dev:frontend   # open http://127.0.0.1:1420 — mock data
```

## How it works

- **Catalog:** bundled `public/catalog.json` is the offline fallback. On
  startup the app refreshes from the remote URL in settings — the GitHub
  raw URL for `catalog.json` in the X Vault repo
  (`raw.githubusercontent.com/YOUR_GITHUB_USERNAME/x-vault/main/
  catalog.json`; replace `YOUR_GITHUB_USERNAME` with the real owner,
  same placeholder as the updater endpoint) — and only replaces the
  local copy after the new catalog validates (every entry needs a
  license, a size, and an executable path; any magnet must be a real
  magnet URI and any `download_url` a valid http(s) URL). The admin
  panel commits catalog updates to that repo file, so this startup
  refresh is what delivers link updates to users; Settings → Catalog
  has a manual "Check for catalog updates" button too.
- **Downloads:** two engines, one queue. A real official magnet goes to
  the librqbit torrent engine (session state lives in the app-data dir, so
  downloads resume after a restart; piece hashes are verified on
  completion; a torrent with no peers for 2 minutes and 0 bytes is
  reported as dead). A verified official `download_url` goes to the HTTP
  downloader (reqwest streaming, pause/resume via Range headers). After a
  direct download lands it is finalized: `.zip` archives are extracted
  into the install folder (a single top-level folder is flattened);
  installer `.exe` files are run silently (NSIS `/S /D=<folder>`) and the
  expected game executable is checked afterwards. A download only becomes
  `Complete` after finalization, so a failed extract/install never shows
  up as installed. Disk space is checked before a download starts.
  Progress for both engines is emitted as `download-progress` every
  second, and the Downloads view shows torrent downloads with peer counts
  and HTTP downloads with an HTTP badge.
- **Install location:** Settings → Install location. The folder picker
  (`Browse…`) opens the native dialog; the choice is saved and both
  engines install into it (one subfolder per game, created if missing).
- **Library:** SQLite stores installed games, playtime, and last played.
  When a game process exits, its session length is added to playtime.
- **Updates (in-app):** Settings → Updates shows the current version and
  a "Check for updates" button. When a newer release is found it shows
  the version and release notes with a "Download and install" button,
  which downloads, installs, and relaunches the app. No update and
  offline states are handled gracefully. See "Releasing an update" below.
- **Tray:** minimizing to tray keeps downloads running; the tray menu has
  pause all / resume all / quit (pauses/resumes both engines).

## Releasing an update (GitHub)

1. **Point the updater at your repo (one-line change).** In
   `src-tauri/tauri.conf.json`, `plugins.updater.endpoints[0]` is
   currently:
   `https://github.com/YOUR_GITHUB_USERNAME/x-vault/releases/latest/download/latest.json`
   Replace `YOUR_GITHUB_USERNAME` with your GitHub username (and
   `x-vault` with the repo name if different). That is the only change
   needed — the public key in the same file already matches the signing
   key below.
2. **Keep the signing key secret.** The private key is
   `.tauri-signing-key` in the project root (gitignored, never commit
   it). Add its contents as a GitHub repository secret named
   `TAURI_SIGNING_PRIVATE_KEY`. The public key is in
   `tauri.conf.json` (`plugins.updater.pubkey`).
3. **Bump the version** in `src-tauri/Cargo.toml`, `src-tauri/
   tauri.conf.json`, and `package.json` (all three must match).
4. **Tag and release.** Push a tag (e.g. `v0.2.1`) and build the release
   with the Tauri GitHub Action (`tauri-apps/tauri-action`), which
   produces the updater artifacts. The release must contain:
   - `latest.json` — the updater manifest (generated by the action from
     the signed artifacts; it lists the new version, notes, and the
     per-platform download URLs + signatures)
   - `X Vault_<version>_x64-setup.exe` — the NSIS installer
   - `X Vault_<version>_x64-setup.exe.sig` — its signature
   - `X Vault_<version>_x64_en-US.msi` + `.msi.sig` (if the MSI target
     is enabled)
   The updater endpoint above downloads `latest.json` from the latest
   release; the app verifies the downloaded installer against the
   signature in it using the public key in `tauri.conf.json`.
5. **Users update in-app:** Settings → Updates → Check for updates →
   Download and install. The app restarts on the new version.

## Catalog sources (v0.2.0)

Every link below was verified on the project's official site / release
page on 2026-12-09. No official torrent/magnet was found for any of
these games — they all distribute by direct download, so the catalog
uses `download_url` and leaves `magnet` empty. Never substitute a
repack/piracy link: this catalog is legally redistributable games only.

| Game | Version | Source | Link type |
| --- | --- | --- | --- |
| OpenTTD | 15.3 | openttd.org/downloads | zip (10.7 MB) |
| 0 A.D. | 0.28.0 | play0ad.com/download, SourceForge zero-ad | NSIS installer (1.62 GB) |
| SuperTuxKart | 1.5 | github.com/supertuxkart/stk-code releases | NSIS installer (723 MB) |
| Xonotic | 0.8.6 | xonotic.org/download | zip (1.18 GB) |
| Mindustry | 160.8 | github.com/Anuken/Mindustry releases | **none yet** — GitHub ships jars only; Windows build is on itch.io |
| Veloren | 0.18.0 | veloren.net/download | **none yet** — ships via the Airshipper launcher |
| Battle for Wesnoth | 1.18.8 | wiki.wesnoth.org/Download, SourceForge wesnoth | NSIS installer (~500 MB, approx.) |
| Endless Sky | 0.11.4 | github.com/endless-sky/endless-sky releases | zip (371 MB) |
| Warzone 2100 | 4.7.0 | github.com/Warzone2100/warzone2100 releases | zip (~376 MB, approx.) |
| Hedgewars | 1.0.0 | hedgewars.org/download.html | NSIS installer (169 MB) |
| Teeworlds | 0.7.5 | github.com/teeworlds/teeworlds releases | zip (9.8 MB) |
| OpenArena | 0.8.8 | openarena.ws, SourceForge oarena | zip (425 MB) |

Sizes marked "approx." are the catalog's best estimate, not a measured
download size. Mindustry and Veloren stay listed with empty links;
Install reports "no official download link yet" for them until a
verified official file link is added.

## Before release — remaining items

1. **Code signing:** the installer is not code-signed, so Windows
   SmartScreen warns on first install ("More info" → "Run anyway").
   Sign with a code-signing certificate to remove the warning.
2. **Icons:** done — `src-tauri/icons/icon.ico` was generated from the
   hexagon mark cropped from the logo. If the logo ever changes, re-run
   `npx tauri icon src-tauri/icons/icon.png` on the Windows machine.
3. **Mindustry / Veloren links:** see the table above — add a verified
   official direct link when one is available; until then Install
   reports them as unavailable instead of failing silently.

## Developer submissions

Developers submit their game with (a) proof they own it or have the rights,
(b) a license that allows redistribution (e.g. GPL, MIT, CC BY), and (c) an
official torrent + cover art. Approved games are added to the catalog with
their own magnet link. The app never lists or links pirated or cracked
content.

## Design

Dark theme only: background `#0C0E13`, panels `#0F1218`, cards `#151922`,
raised `#232836`, borders `#2A2F3A`, text `#F5F7FA`, muted `#8A93A6`,
violet `#7C5CFF` (hover `#8E72FF`), cyan `#22D3EE`. Inter 400/500 only.
Animations per spec (0.7s hero crossfade, staggered slide-ups, 5s carousel
timer, card lift + 1.25x cover zoom) with `prefers-reduced-motion`
respected. Logo: Ashad's X Vault lockup (`public/logo.png`); the app icon
is the hexagon mark cropped from it.
