<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { coverGradient } from "../mock";
  import { openGame } from "../store";
  import { installGame, launchGame } from "../api";
  import { downloads, library } from "../store";
  import type { GameEntry } from "../types";

  let { games }: { games: GameEntry[] } = $props();

  let index = $state(0);
  let paused = $state(false);
  let progress = $state(0);
  let timer: ReturnType<typeof setInterval> | null = null;

  const current = $derived(games[index % games.length]);
  const installed = $derived($library.some((g) => g.gameId === current?.id));

  function startTimer() {
    stopTimer();
    progress = 0;
    timer = setInterval(() => {
      if (paused || games.length === 0) return;
      progress += 100 / 50; // 5s at 100ms ticks
      if (progress >= 100) {
        index = (index + 1) % games.length;
        progress = 0;
      }
    }, 100);
  }

  function stopTimer() {
    if (timer) clearInterval(timer);
    timer = null;
  }

  function jump(i: number) {
    index = i;
    startTimer();
  }

  async function primaryAction() {
    if (!current) return;
    if (installed) {
      await launchGame(current.id);
    } else {
      const dl = await installGame(current.id);
      downloads.update((d) => [...d.filter((x) => x.gameId !== current.id), dl]);
    }
  }

  onMount(startTimer);
  onDestroy(stopTimer);
</script>

<!-- Featured carousel: large banner left, 4–5 game list right. The active
     item has a 2px violet progress bar filling over 5s, then advances.
     Hovering pauses the timer. -->
<div
  class="flex gap-4"
  onmouseenter={() => (paused = true)}
  onmouseleave={() => (paused = false)}
  role="region"
  aria-label="Featured games"
>
  {#key current?.id}
    <section class="anim-fade-in relative h-[240px] min-w-0 flex-1 overflow-hidden rounded-card border border-border/50 bg-panel">
      <div class="pointer-events-none absolute -right-8 -top-14 h-64 w-64 rotate-12 rounded-[28px] opacity-25" style={`background: ${coverGradient(current.id)}`}></div>
      <div class="relative flex h-full flex-col justify-end p-6">
        <p class="anim-fade-slide-up text-xs font-medium uppercase tracking-[0.14em] text-cyanx" style="animation-delay: 0.15s">
          {current.genres.join(" · ")}
        </p>
        <h2 class="anim-fade-slide-up mt-1.5 text-2xl font-medium" style="animation-delay: 0.25s">{current.title}</h2>
        <p class="anim-fade-slide-up mt-1.5 line-clamp-2 max-w-[480px] text-sm leading-relaxed text-muted" style="animation-delay: 0.35s">
          {current.tagline} — {current.description}
        </p>
        <div class="anim-fade-slide-up mt-4" style="animation-delay: 0.45s">
          <button
            class="btn-press rounded-btn bg-violet px-5 py-2.5 text-sm font-medium text-white transition-colors duration-200 hover:bg-violet-hover"
            onclick={primaryAction}
          >
            {installed ? "Play now" : "Install"}
          </button>
        </div>
      </div>
    </section>
  {/key}

  <div class="flex w-[300px] shrink-0 flex-col gap-1">
    {#each games.slice(0, 5) as game, i}
      {@const active = i === index % games.length}
      <button
        class="flex items-center gap-3 rounded-row px-2 py-1.5 text-left transition-colors duration-200 {active ? 'bg-raised' : 'hover:bg-raised/60'}"
        onclick={() => jump(i)}
      >
        <span
          class="flex h-[34px] w-[34px] shrink-0 items-center justify-center rounded-row text-sm font-medium text-white/90"
          style={`background: ${coverGradient(game.id)}`}
        >
          {game.title.charAt(0)}
        </span>
        <span class="min-w-0 flex-1">
          <span class="block truncate text-[13px] font-medium text-ink">{game.title}</span>
          <span class="block truncate text-[11px] text-muted">{game.tagline}</span>
          {#if active}
            <span class="mt-1 block h-[2px] w-full overflow-hidden rounded-full bg-border">
              <span class="block h-full bg-violet transition-[width] duration-100 ease-linear" style={`width: ${progress}%`}></span>
            </span>
          {/if}
        </span>
      </button>
    {/each}
  </div>
</div>
