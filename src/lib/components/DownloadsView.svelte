<script lang="ts">
  import { Pause, Play, X } from "lucide-svelte";
  import { coverGradient } from "../mock";
  import { formatBytes, formatEta, formatSpeed } from "../types";
  import { downloads, settings } from "../store";
  import { cancelDownload, pauseDownload, resumeDownload, setSpeedLimits } from "../api";

  const active = $derived($downloads.filter((d) => d.status === "Downloading" || d.status === "Paused" || d.status === "Seeding"));
  const completed = $derived($downloads.filter((d) => d.status === "Complete"));
  const failed = $derived($downloads.filter((d) => d.status === "Error"));

  function percent(d: { downloadedBytes: number; totalBytes: number }): number {
    return d.totalBytes === 0 ? 0 : (d.downloadedBytes / d.totalBytes) * 100;
  }

  async function applyLimits() {
    if (!$settings) return;
    await setSpeedLimits($settings.downloadLimitKbps, $settings.uploadLimitKbps);
  }
</script>

<div class="px-6 pb-8">
  <h1 class="pt-4 text-xl font-medium">Downloads</h1>

  <!-- Global speed limit controls -->
  <div class="mt-4 flex flex-wrap items-center gap-4 rounded-card border border-border/50 bg-panel p-4 text-sm">
    <label class="flex items-center gap-2 text-muted">
      Download limit
      <input
        type="number"
        min="0"
        placeholder="Unlimited"
        class="w-28 rounded-btn border border-border bg-card px-2.5 py-1.5 text-sm text-ink placeholder:text-muted focus:border-violet focus:outline-none"
        value={$settings?.downloadLimitKbps ?? ""}
        onchange={(e) => {
          if ($settings) {
            const v = (e.target as HTMLInputElement).value;
            $settings.downloadLimitKbps = v === "" ? null : Number(v);
            applyLimits();
          }
        }}
      />
      <span class="text-xs">KB/s</span>
    </label>
    <label class="flex items-center gap-2 text-muted">
      Upload limit
      <input
        type="number"
        min="0"
        placeholder="Unlimited"
        class="w-28 rounded-btn border border-border bg-card px-2.5 py-1.5 text-sm text-ink placeholder:text-muted focus:border-violet focus:outline-none"
        value={$settings?.uploadLimitKbps ?? ""}
        onchange={(e) => {
          if ($settings) {
            const v = (e.target as HTMLInputElement).value;
            $settings.uploadLimitKbps = v === "" ? null : Number(v);
            applyLimits();
          }
        }}
      />
      <span class="text-xs">KB/s</span>
    </label>
    <span class="ml-auto text-xs text-muted">{active.length} active · {completed.length} completed</span>
  </div>

  {#if active.length === 0 && failed.length === 0}
    <div class="mt-6 rounded-card border border-border/50 bg-panel p-10 text-center">
      <p class="text-sm text-muted">No active downloads. Install a game from the Store and it will show up here.</p>
    </div>
  {:else}
    <div class="mt-4 flex flex-col gap-3">
      {#each [...active, ...failed] as d}
        <div class="anim-fade-in rounded-card border border-border/50 bg-card p-4">
          <div class="flex items-center gap-3">
            <span class="flex h-[34px] w-[34px] shrink-0 items-center justify-center rounded-row text-sm font-medium text-white/90" style={`background: ${coverGradient(d.gameId)}`}>
              {d.name.charAt(0)}
            </span>
            <div class="min-w-0 flex-1">
              <p class="truncate text-sm font-medium">{d.name}</p>
              <p class="text-xs text-muted">
                {formatBytes(d.downloadedBytes)} / {formatBytes(d.totalBytes)} · {formatSpeed(d.speedBps)} · ETA {formatEta(d.etaSeconds)}{d.source === "http" ? " · HTTP" : ` · ${d.peers} peers`}
              </p>
            </div>
            <div class="flex items-center gap-1.5">
              {#if d.status === "Downloading" || d.status === "Seeding"}
                <button class="btn-press flex h-8 w-8 items-center justify-center rounded-btn text-muted transition-colors duration-200 hover:bg-raised hover:text-ink" aria-label="Pause" onclick={() => pauseDownload(d.id)}>
                  <Pause size={15} />
                </button>
              {:else if d.status === "Paused"}
                <button class="btn-press flex h-8 w-8 items-center justify-center rounded-btn text-muted transition-colors duration-200 hover:bg-raised hover:text-ink" aria-label="Resume" onclick={() => resumeDownload(d.id)}>
                  <Play size={15} />
                </button>
              {/if}
              <button class="btn-press flex h-8 w-8 items-center justify-center rounded-btn text-muted transition-colors duration-200 hover:bg-raised hover:text-red-400" aria-label="Cancel" onclick={() => cancelDownload(d.id, true)}>
                <X size={15} />
              </button>
            </div>
          </div>
          <div class="mt-3 h-1.5 w-full overflow-hidden rounded-full bg-border">
            <div class="h-full rounded-full bg-violet transition-[width] duration-500 ease-out" style={`width: ${percent(d)}%`}></div>
          </div>
          {#if d.status === "Error" && d.error}
            <p class="mt-2 text-xs text-red-400">{d.error}</p>
          {/if}
          {#if d.status === "Seeding"}
            <p class="mt-2 text-xs text-cyanx">Seeding — sharing with other downloaders.</p>
          {/if}
        </div>
      {/each}
    </div>
  {/if}

  {#if completed.length > 0}
    <h2 class="mt-8 text-base font-medium">Completed</h2>
    <div class="mt-3 flex flex-col gap-2">
      {#each completed as d}
        <div class="flex items-center gap-3 rounded-card border border-border/50 bg-panel px-4 py-3">
          <span class="flex h-[34px] w-[34px] shrink-0 items-center justify-center rounded-row text-sm font-medium text-white/90" style={`background: ${coverGradient(d.gameId)}`}>
            {d.name.charAt(0)}
          </span>
          <p class="flex-1 truncate text-sm font-medium">{d.name}</p>
          <span class="text-xs text-muted">{formatBytes(d.totalBytes)}</span>
          <span class="rounded-full bg-cyanx/15 px-2 py-0.5 text-[11px] font-medium text-cyanx">Completed</span>
        </div>
      {/each}
    </div>
  {/if}
</div>
