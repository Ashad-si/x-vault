// Shared UI state (classic Svelte stores — simple, testable, no runes needed
// for cross-component state).

import { writable } from "svelte/store";
import type { AppSettings, DownloadProgress, GameEntry, InstalledGame, StoreTab, View } from "./types";

export const view = writable<View>("store");
export const storeTab = writable<StoreTab>("discover");
export const searchQuery = writable("");
export const selectedGame = writable<GameEntry | null>(null);
export const catalog = writable<GameEntry[]>([]);
export const catalogLoading = writable(true);
export const downloads = writable<DownloadProgress[]>([]);
export const library = writable<InstalledGame[]>([]);
export const runningGames = writable<string[]>([]);
export const settings = writable<AppSettings | null>(null);

export function goTo(v: View) {
  view.set(v);
  selectedGame.set(null);
}

export function openGame(game: GameEntry) {
  selectedGame.set(game);
}
