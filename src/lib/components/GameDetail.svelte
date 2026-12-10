<script lang="ts">
  import { ChevronLeft } from "lucide-svelte";
  import { coverGradient } from "../mock";
  import { formatBytes } from "../types";
  import type { GameEntry } from "../types";
  import { downloads, library, selectedGame } from "../store";
  import { installGame, launchGame } from "../api";

  let { game }: { game: GameEntry } = $props();

  const installed = $derived($library.some((g) => g.gameId === game.id));
  let shot = $state(0);

  async function primaryAction() {
    if (installed) {
      await launchGame(game.id);
    } else {
      const dl = await installGame(game.id);
      downloads.update((d) => [...d.filter((x) => x.gameId !== game.id), dl]);
    }
  }
</script>

<div class="anim-fade-in px-6 pb-8">
  <button class="btn-press mt-2 flex items-center gap-1 text-sm text-muted transition-colors duration-200 hover:text-ink" onclick={() => selectedGame.set(null)}>
    <ChevronLeft size={16} /> Back to Store
  </button>

  <!-- Large banner -->
  <div class="relative mt-4 h-[240px] overflow-hidden rounded-card border border-border/50" style={`background: ${coverGradient(game.id)}`}>
    <div class="absolute inset-0 bg-gradient-to-t from-bg via-bg/40 to-transparent"></div>
    <div class="absolute bottom-0 left-0 p-6">
      <p class="text-xs font-medium uppercase tracking-[0.14em] text-cyanx">{game.genres.join(" · ")}</p>
      <h1 class="mt-1 text-3xl font-medium">{game.title}</h1>
      <p class="mt-1 text-sm text-muted">{game.tagline}</p>
    </div>
    <div class="anim-cover-in absolute bottom-6 right-6 hidden h-[120px] w-[120px] items-center justify-center rounded-card bg-black/30 text-5xl font-medium text-white/90 md:flex">
      {game.title.charAt(0)}
    </div>
  </div>

  <div class="mt-6 grid grid-cols-[1fr_300px] gap-6">
    <div>
      <h2 class="text-base font-medium">About this game</h2>
      <p class="mt-2 text-sm leading-relaxed text-muted">{game.description}</p>

      <h2 class="mt-6 text-base font-medium">Screenshots</h2>
      {#if game.screenshots.length > 0}
        <div class="mt-3 overflow-hidden rounded-card border border-border/50">
          <img src={game.screenshots[shot]} alt={`${game.title} screenshot ${shot + 1}`} class="h-[240px] w-full object-cover" />
        </div>
        <div class="mt-2 flex gap-2">
          {#each game.screenshots as _, i}
            <button class="h-2 w-6 rounded-full transition-colors duration-200 {i === shot ? 'bg-violet' : 'bg-border'}" aria-label={`Screenshot ${i + 1}`} onclick={() => (shot = i)}></button>
          {/each}
        </div>
      {:else}
        <div class="mt-3 flex h-[180px] items-center justify-center rounded-card border border-border/50 bg-panel text-sm text-muted">
          Screenshots ship with the official catalog update.
        </div>
      {/if}
    </div>

    <div class="rounded-card border border-border/50 bg-panel p-5">
      <div class="flex items-center gap-3">
        <button
          class="btn-press flex-1 rounded-btn bg-violet px-5 py-2.5 text-sm font-medium text-white transition-colors duration-200 hover:bg-violet-hover"
          onclick={primaryAction}
        >
          {installed ? "Play" : "Install"}
        </button>
        <span class="text-sm text-muted">{formatBytes(game.sizeBytes)}</span>
      </div>
      <dl class="mt-5 space-y-3 text-sm">
        <div class="flex justify-between"><dt class="text-muted">License</dt><dd class="font-medium">{game.license}</dd></div>
        <div class="flex justify-between"><dt class="text-muted">Version</dt><dd class="font-medium">{game.version}</dd></div>
        <div class="flex justify-between"><dt class="text-muted">Size</dt><dd class="font-medium">{formatBytes(game.sizeBytes)}</dd></div>
        <div class="flex justify-between"><dt class="text-muted">Price</dt><dd class="font-medium text-cyanx">Free</dd></div>
      </dl>
      <h3 class="mt-5 text-sm font-medium">System requirements</h3>
      <dl class="mt-2 space-y-2 text-[13px]">
        <div class="flex justify-between gap-3"><dt class="text-muted">OS</dt><dd class="text-right">{game.requirements.os}</dd></div>
        <div class="flex justify-between gap-3"><dt class="text-muted">CPU</dt><dd class="text-right">{game.requirements.cpu}</dd></div>
        <div class="flex justify-between gap-3"><dt class="text-muted">Memory</dt><dd class="text-right">{game.requirements.memory}</dd></div>
        <div class="flex justify-between gap-3"><dt class="text-muted">Storage</dt><dd class="text-right">{game.requirements.storage}</dd></div>
        <div class="flex justify-between gap-3"><dt class="text-muted">Graphics</dt><dd class="text-right">{game.requirements.graphics}</dd></div>
      </dl>
    </div>
  </div>
</div>
