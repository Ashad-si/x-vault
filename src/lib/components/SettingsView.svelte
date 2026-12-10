<script lang="ts">
  import { onMount } from "svelte";
  import { checkForUpdates, downloadAndInstallUpdate, getAppVersion, pickInstallFolder, refreshCatalog, saveSettings } from "../api";
  import type { UpdateInfo } from "../api";
  import { catalog, settings } from "../store";
  import { formatBytes } from "../types";

  let notice = $state("");
  let checking = $state(false);

  // --- Updates section ---
  let appVersion = $state("…");
  let updateStatus = $state<"idle" | "checking" | "up-to-date" | "available" | "error" | "downloading" | "done">("idle");
  let updateInfo = $state<UpdateInfo | null>(null);
  let updateError = $state("");
  let dlDownloaded = $state(0);
  let dlTotal = $state<number | null>(null);

  onMount(async () => {
    appVersion = await getAppVersion();
  });

  async function persist() {
    if (!$settings) return;
    await saveSettings($settings);
    notice = "Settings saved.";
    setTimeout(() => (notice = ""), 2500);
  }

  async function browseFolder() {
    const picked = await pickInstallFolder();
    if (picked && $settings) {
      $settings.installFolder = picked;
      await persist();
    }
  }

  async function checkCatalog() {
    checking = true;
    const games = await refreshCatalog();
    catalog.set(games);
    checking = false;
    notice = `Catalog updated — ${games.length} games available.`;
    setTimeout(() => (notice = ""), 3000);
  }

  async function checkUpdates() {
    updateStatus = "checking";
    updateError = "";
    updateInfo = null;
    try {
      const found = await checkForUpdates();
      if (found) {
        updateInfo = found;
        updateStatus = "available";
      } else {
        updateStatus = "up-to-date";
      }
    } catch {
      updateStatus = "error";
      updateError = "Couldn't reach the update server — check your connection and try again.";
    }
  }

  async function installUpdate() {
    updateStatus = "downloading";
    dlDownloaded = 0;
    dlTotal = null;
    try {
      await downloadAndInstallUpdate((e) => {
        if (e.kind === "started") dlTotal = e.contentLength;
        else if (e.kind === "progress") dlDownloaded += e.chunkLength;
        else if (e.kind === "finished") updateStatus = "done";
      });
    } catch {
      updateStatus = "error";
      updateError = "The update download failed — check your connection and try again.";
    }
  }

  function toggle(key: "startWithWindows" | "minimizeToTray" | "seedAfterDownload") {
    if (!$settings) return;
    $settings[key] = !$settings[key];
    persist();
  }
</script>

<div class="max-w-[640px] px-6 pb-8">
  <h1 class="pt-4 text-xl font-medium">Settings</h1>
  {#if notice}
    <p class="anim-fade-in mt-2 text-sm text-cyanx">{notice}</p>
  {/if}

  {#if $settings}
    <div class="mt-4 flex flex-col gap-4">
      <section class="rounded-card border border-border/50 bg-panel p-5">
        <h2 class="text-sm font-medium">Install location</h2>
        <label class="mt-3 block text-xs text-muted" for="install-folder">Default install folder</label>
        <div class="mt-1.5 flex gap-2">
          <input
            id="install-folder"
            type="text"
            class="min-w-0 flex-1 rounded-btn border border-border bg-card px-3 py-2 text-sm text-ink focus:border-violet focus:outline-none"
            bind:value={$settings.installFolder}
            onchange={persist}
          />
          <button
            class="btn-press shrink-0 rounded-btn border border-border bg-card px-4 py-2 text-sm font-medium text-ink transition-colors duration-200 hover:bg-raised"
            onclick={browseFolder}
          >
            Browse…
          </button>
        </div>
        <p class="mt-2 text-xs leading-relaxed text-muted">
          Games download and install into this folder (one subfolder per game). It is created if it doesn't exist yet.
        </p>
      </section>

      <section class="rounded-card border border-border/50 bg-panel p-5">
        <h2 class="text-sm font-medium">Updates</h2>
        <p class="mt-2 text-xs leading-relaxed text-muted">
          Current version: <span class="text-ink">{appVersion}</span>
        </p>
        {#if updateStatus === "up-to-date"}
          <p class="mt-2 text-sm text-cyanx">You're on the latest version.</p>
        {:else if updateStatus === "available" && updateInfo}
          <div class="mt-3 rounded-btn border border-violet/40 bg-violet/10 p-3">
            <p class="text-sm font-medium">Version {updateInfo.version} is available</p>
            {#if updateInfo.date}
              <p class="mt-0.5 text-xs text-muted">Released {updateInfo.date}</p>
            {/if}
            {#if updateInfo.body}
              <p class="mt-2 whitespace-pre-line text-xs leading-relaxed text-muted">{updateInfo.body}</p>
            {/if}
            <button
              class="btn-press mt-3 rounded-btn bg-violet px-4 py-2 text-sm font-medium text-white transition-colors duration-200 hover:bg-violet-hover disabled:opacity-50"
              onclick={installUpdate}
            >
              Download and install
            </button>
          </div>
        {:else if updateStatus === "downloading"}
          <div class="mt-3">
            <p class="text-sm">Downloading update… {formatBytes(dlDownloaded)}{dlTotal ? ` / ${formatBytes(dlTotal)}` : ""}</p>
            {#if dlTotal}
              <div class="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-border">
                <div class="h-full rounded-full bg-violet transition-[width] duration-500 ease-out" style={`width: ${Math.min(100, (dlDownloaded / dlTotal) * 100)}%`}></div>
              </div>
            {/if}
            <p class="mt-2 text-xs text-muted">The app will restart once the update is installed.</p>
          </div>
        {:else if updateStatus === "done"}
          <p class="mt-2 text-sm text-cyanx">Update installed — restarting…</p>
        {:else if updateStatus === "error"}
          <p class="mt-2 text-sm text-red-400">{updateError}</p>
        {/if}
        <button
          class="btn-press mt-3 rounded-btn bg-violet px-4 py-2 text-sm font-medium text-white transition-colors duration-200 hover:bg-violet-hover disabled:opacity-50"
          disabled={updateStatus === "checking" || updateStatus === "downloading"}
          onclick={checkUpdates}
        >
          {updateStatus === "checking" ? "Checking…" : "Check for updates"}
        </button>
      </section>

      <section class="rounded-card border border-border/50 bg-panel p-5">
        <h2 class="text-sm font-medium">Bandwidth</h2>
        <div class="mt-3 grid grid-cols-2 gap-4">
          <label class="block text-xs text-muted">
            Download limit (KB/s, empty = unlimited)
            <input
              type="number"
              min="0"
              class="mt-1.5 w-full rounded-btn border border-border bg-card px-3 py-2 text-sm text-ink placeholder:text-muted focus:border-violet focus:outline-none"
              value={$settings.downloadLimitKbps ?? ""}
              onchange={(e) => {
                const v = (e.target as HTMLInputElement).value;
                $settings.downloadLimitKbps = v === "" ? null : Number(v);
                persist();
              }}
            />
          </label>
          <label class="block text-xs text-muted">
            Upload limit (KB/s, empty = unlimited)
            <input
              type="number"
              min="0"
              class="mt-1.5 w-full rounded-btn border border-border bg-card px-3 py-2 text-sm text-ink placeholder:text-muted focus:border-violet focus:outline-none"
              value={$settings.uploadLimitKbps ?? ""}
              onchange={(e) => {
                const v = (e.target as HTMLInputElement).value;
                $settings.uploadLimitKbps = v === "" ? null : Number(v);
                persist();
              }}
            />
          </label>
        </div>
        <label class="mt-4 block text-xs text-muted" for="max-concurrent">Max concurrent downloads</label>
        <input
          id="max-concurrent"
          type="number"
          min="1"
          max="10"
          class="mt-1.5 w-28 rounded-btn border border-border bg-card px-3 py-2 text-sm text-ink focus:border-violet focus:outline-none"
          bind:value={$settings.maxConcurrentDownloads}
          onchange={persist}
        />
      </section>

      <section class="rounded-card border border-border/50 bg-panel p-5">
        <h2 class="text-sm font-medium">Behaviour</h2>
        <div class="mt-3 flex flex-col gap-3 text-sm">
          <label class="flex cursor-pointer items-center justify-between gap-4">
            <span>Start with Windows</span>
            <input type="checkbox" checked={$settings.startWithWindows} onchange={() => toggle("startWithWindows")} class="h-4 w-4 accent-violet" />
          </label>
          <label class="flex cursor-pointer items-center justify-between gap-4">
            <span>Minimize to tray</span>
            <input type="checkbox" checked={$settings.minimizeToTray} onchange={() => toggle("minimizeToTray")} class="h-4 w-4 accent-violet" />
          </label>
          <label class="flex cursor-pointer items-center justify-between gap-4">
            <span>Seed after download</span>
            <input type="checkbox" checked={$settings.seedAfterDownload} onchange={() => toggle("seedAfterDownload")} class="h-4 w-4 accent-violet" />
          </label>
        </div>
      </section>

      <section class="rounded-card border border-border/50 bg-panel p-5">
        <h2 class="text-sm font-medium">Catalog</h2>
        <p class="mt-2 text-xs leading-relaxed text-muted">
          The catalog refreshes from <span class="text-ink">{$settings.catalogUrl}</span> on startup, with the bundled copy as the offline fallback.
        </p>
        <button
          class="btn-press mt-3 rounded-btn bg-violet px-4 py-2 text-sm font-medium text-white transition-colors duration-200 hover:bg-violet-hover disabled:opacity-50"
          disabled={checking}
          onclick={checkCatalog}
        >
          {checking ? "Checking…" : "Check for catalog updates"}
        </button>
      </section>
    </div>
  {:else}
    <div class="skeleton mt-4 h-[300px] w-full"></div>
  {/if}
</div>
