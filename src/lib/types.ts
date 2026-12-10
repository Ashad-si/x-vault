// Types mirror the Rust structs (serde camelCase) in src-tauri/src/*.rs.

export interface Requirements {
  os: string;
  cpu: string;
  memory: string;
  storage: string;
  graphics: string;
}

export interface GameEntry {
  id: string;
  title: string;
  tagline: string;
  description: string;
  genres: string[];
  license: string;
  version: string;
  sizeBytes: number;
  coverUrl: string;
  bannerUrl: string;
  screenshots: string[];
  magnet: string;
  /** Official direct-download URL (HTTP downloader); empty when the game
   * has no verified direct link. */
  downloadUrl: string;
  executablePath: string;
  requirements: Requirements;
}

export type DownloadStatus = "Downloading" | "Paused" | "Seeding" | "Complete" | "Error";

export interface DownloadProgress {
  id: string;
  gameId: string;
  name: string;
  installPath: string;
  totalBytes: number;
  downloadedBytes: number;
  speedBps: number;
  etaSeconds: number | null;
  peers: number;
  status: DownloadStatus;
  error: string | null;
  /** "torrent" or "http" — where the bytes come from. */
  source: string;
}

export interface InstalledGame {
  gameId: string;
  title: string;
  version: string;
  installPath: string;
  sizeBytes: number;
  playtimeSeconds: number;
  lastPlayed: string | null;
  installedAt: string;
}

export interface AppSettings {
  installFolder: string;
  downloadLimitKbps: number | null;
  uploadLimitKbps: number | null;
  maxConcurrentDownloads: number;
  startWithWindows: boolean;
  minimizeToTray: boolean;
  seedAfterDownload: boolean;
  catalogUrl: string;
}

export type View = "store" | "library" | "downloads" | "settings";
export type StoreTab = "discover" | "browse" | "news";

export function formatBytes(bytes: number): string {
  if (bytes >= 1_000_000_000) return `${(bytes / 1_000_000_000).toFixed(1)} GB`;
  if (bytes >= 1_000_000) return `${Math.round(bytes / 1_000_000)} MB`;
  if (bytes >= 1_000) return `${Math.round(bytes / 1_000)} KB`;
  return `${bytes} B`;
}

export function formatSpeed(bps: number): string {
  if (bps <= 0) return "0 B/s";
  return `${formatBytes(bps)}/s`;
}

export function formatEta(seconds: number | null): string {
  if (seconds == null) return "—";
  if (seconds < 60) return `${seconds}s`;
  const m = Math.floor(seconds / 60);
  if (m < 60) return `${m}m ${seconds % 60}s`;
  return `${Math.floor(m / 60)}h ${m % 60}m`;
}

export function formatPlaytime(seconds: number): string {
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  if (h === 0) return `${m}m`;
  return `${h}h ${m}m`;
}
