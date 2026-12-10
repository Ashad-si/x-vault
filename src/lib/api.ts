// IPC layer. Every call tries the real Tauri backend first and falls back
// to mock data when the app runs in a plain browser (UI-first dev) or when
// a command fails. The UI never has to know which one answered.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getVersion } from "@tauri-apps/api/app";
import { check } from "@tauri-apps/plugin-updater";
import { open } from "@tauri-apps/plugin-dialog";
import { relaunch } from "@tauri-apps/plugin-process";
import type { AppSettings, DownloadProgress, GameEntry, InstalledGame } from "./types";
import { MOCK_DOWNLOADS, MOCK_GAMES, MOCK_LIBRARY, MOCK_SETTINGS } from "./mock";

function inTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

async function tryInvoke<T>(cmd: string, args: Record<string, unknown>, fallback: T): Promise<T> {
  if (!inTauri()) {
    await new Promise((r) => setTimeout(r, 350)); // simulate a fetch
    return fallback;
  }
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    console.warn(`[x-vault] ${cmd} failed, using mock data:`, e);
    return fallback;
  }
}

export async function getCatalog(): Promise<GameEntry[]> {
  return tryInvoke("get_catalog", {}, MOCK_GAMES);
}

export async function refreshCatalog(): Promise<GameEntry[]> {
  return tryInvoke("refresh_catalog", {}, MOCK_GAMES);
}

export async function searchCatalog(query: string, installedOnly = false): Promise<GameEntry[]> {
  const games = await getCatalog();
  const q = query.trim().toLowerCase();
  const installed = new Set((await getLibrary()).map((g) => g.gameId));
  return games.filter(
    (g) =>
      (q === "" ||
        g.title.toLowerCase().includes(q) ||
        g.description.toLowerCase().includes(q) ||
        g.genres.some((t) => t.toLowerCase().includes(q))) &&
      (!installedOnly || installed.has(g.id)),
  );
}

export async function installGame(gameId: string): Promise<DownloadProgress> {
  const game = MOCK_GAMES.find((g) => g.id === gameId)!;
  return tryInvoke("install_game", { gameId }, {
    id: `mock-${gameId}`,
    gameId,
    name: game.title,
    installPath: `C:\\Games\\X Vault\\${gameId}`,
    totalBytes: game.sizeBytes,
    downloadedBytes: 0,
    speedBps: 0,
    etaSeconds: null,
    peers: 0,
    status: "Downloading",
    error: null,
    source: "torrent",
  } satisfies DownloadProgress);
}

export async function pauseDownload(id: string): Promise<void> {
  await tryInvoke("pause_download", { id }, undefined);
}

export async function resumeDownload(id: string): Promise<void> {
  await tryInvoke("resume_download", { id }, undefined);
}

export async function cancelDownload(id: string, deleteFiles = true): Promise<void> {
  await tryInvoke("cancel_download", { id, deleteFiles }, undefined);
}

export async function getDownloads(): Promise<DownloadProgress[]> {
  return tryInvoke("get_downloads", {}, MOCK_DOWNLOADS);
}

export async function setSpeedLimits(downloadKbps: number | null, uploadKbps: number | null): Promise<void> {
  await tryInvoke("set_speed_limits", { downloadKbps, uploadKbps }, undefined);
}

export async function getLibrary(): Promise<InstalledGame[]> {
  return tryInvoke("get_library", {}, MOCK_LIBRARY);
}

export async function launchGame(gameId: string): Promise<void> {
  await tryInvoke("launch_game", { gameId }, undefined);
}

export async function stopGame(gameId: string): Promise<void> {
  await tryInvoke("stop_game", { gameId }, undefined);
}

export async function getRunningGames(): Promise<string[]> {
  return tryInvoke("get_running_games", {}, []);
}

export async function uninstallGame(gameId: string, deleteFiles = true): Promise<void> {
  await tryInvoke("uninstall_game", { gameId, deleteFiles }, undefined);
}

export async function verifyFiles(gameId: string): Promise<boolean> {
  return tryInvoke("verify_files", { gameId }, true);
}

export async function openInstallFolder(gameId: string): Promise<void> {
  await tryInvoke("open_install_folder", { gameId }, undefined);
}

export async function getSettings(): Promise<AppSettings> {
  return tryInvoke("get_settings", {}, MOCK_SETTINGS);
}

export async function saveSettings(settings: AppSettings): Promise<void> {
  await tryInvoke("save_settings", { settings }, undefined);
}

/** Open the native folder picker; returns the chosen path or null when
 * the user cancels. In a plain browser there is no picker, so null. */
export async function pickInstallFolder(): Promise<string | null> {
  if (!inTauri()) return null;
  try {
    const picked = await open({ directory: true, multiple: false, title: "Choose install folder" });
    return typeof picked === "string" ? picked : null;
  } catch (e) {
    console.warn("[x-vault] folder picker failed:", e);
    return null;
  }
}

// ---------------------------------------------------------------------------
// App updates (Tauri updater plugin — GitHub releases, see README)
// ---------------------------------------------------------------------------

export interface UpdateInfo {
  version: string;
  date: string | null;
  body: string | null;
}

export type UpdateProgressEvent =
  | { kind: "started"; contentLength: number | null }
  | { kind: "progress"; chunkLength: number }
  | { kind: "finished" };

export async function getAppVersion(): Promise<string> {
  if (!inTauri()) return "0.2.0";
  try {
    return await getVersion();
  } catch {
    return "0.2.0";
  }
}

/** Check the update endpoint. Returns null when up to date; throws when
 * the check itself fails (offline / no release yet), so the caller can
 * show a proper error instead of "no update". */
export async function checkForUpdates(): Promise<UpdateInfo | null> {
  if (!inTauri()) return null;
  const update = await check();
  if (!update) return null;
  return { version: update.version, date: update.date ?? null, body: update.body ?? null };
}

/** Download the pending update, install it, and relaunch the app. */
export async function downloadAndInstallUpdate(
  onProgress: (e: UpdateProgressEvent) => void,
): Promise<void> {
  if (!inTauri()) return;
  const update = await check();
  if (!update) return;
  await update.downloadAndInstall((event) => {
    if (event.event === "Started") {
      onProgress({ kind: "started", contentLength: event.data.contentLength ?? null });
    } else if (event.event === "Progress") {
      onProgress({ kind: "progress", chunkLength: event.data.chunkLength });
    } else if (event.event === "Finished") {
      onProgress({ kind: "finished" });
    }
  });
  await relaunch();
}

/** Subscribe to the backend's `download-progress` events (about 1/second). */
export async function onDownloadProgress(cb: (d: DownloadProgress[]) => void): Promise<() => void> {
  if (!inTauri()) return () => {};
  try {
    const unlisten = await listen<DownloadProgress[]>("download-progress", (e) => cb(e.payload));
    return unlisten;
  } catch (e) {
    console.warn("[x-vault] could not listen for download-progress:", e);
    return () => {};
  }
}
