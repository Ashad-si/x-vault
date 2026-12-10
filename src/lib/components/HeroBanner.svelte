<script lang="ts">
  import { coverGradient } from "../mock";
  import { openGame } from "../store";
  import { formatBytes } from "../types";
  import type { GameEntry } from "../types";
  import { library } from "../store";
  import { installGame, launchGame } from "../api";
  import { downloads } from "../store";

  let { game }: { game: GameEntry } = $props();

  const installed = $derived($library.some((g) => g.gameId === game.id));

  async function primaryAction() {
    if (installed) {
      await launchGame(game.id);
    } else {
      const dl = await installGame(game.id);
      downloads.update((d) => [...d.filter((x) => x.gameId !== game.id), dl]);
    }
  }
</script>

<!-- Hero banner (~230px, 12px radius, 0.5px border). Title, tag, description
     and button stagger in; the large cover art scales/rotates into place. -->
{#key game.id}
  <section class="anim-fade-in relative h-[230px] overflow-hidden rounded-card border border-border/50 bg-panel">
    <!-- Original angled artwork shapes -->
    <div class="pointer-events-none absolute -right-10 -top-16 h-72 w-72 rotate-12 rounded-[32px] opacity-25" style={`background: ${coverGradient(game.id)}`}></div>
    <div class="pointer-events-none absolute -bottom-20 right-40 h-48 w-48 -rotate-12 rounded-[28px] border border-violet/40"></div>

    <div class="relative flex h-full items-center gap-8 p-7">
      <div class="min-w-0 max-w-[560px]">
        <p class="anim-fade-slide-up text-xs font-medium uppercase tracking-[0.14em] text-cyanx" style="animation-delay: 0.15s">
          {game.genres.join(" · ")}
        </p>
        <h1 class="anim-fade-slide-up mt-2 truncate text-[32px] font-medium leading-tight" style="animation-delay: 0.25s">
          {game.title}
        </h1>
        <p class="anim-fade-slide-up mt-2 line-clamp-2 text-sm leading-relaxed text-muted" style="animation-delay: 0.35s">
          {game.description}
        </p>
        <div class="anim-fade-slide-up mt-5 flex items-center gap-3" style="animation-delay: 0.45s">
          <button
            class="btn-press rounded-btn bg-white px-5 py-2.5 text-sm font-medium text-black transition-colors duration-200 hover:bg-white/90"
            onclick={primaryAction}
          >
            {installed ? "Play now" : "Install"}
          </button>
          <span class="text-sm text-muted">{formatBytes(game.sizeBytes)} · {game.license} · Free</span>
          <button class="btn-press text-sm font-medium text-muted transition-colors duration-200 hover:text-ink" onclick={() => openGame(game)}>
            Details →
          </button>
        </div>
      </div>

      <div class="anim-cover-in ml-auto hidden h-[170px] w-[170px] shrink-0 items-center justify-center rounded-card text-6xl font-medium text-white/90 shadow-card md:flex" style={`background: ${coverGradient(game.id)}`}>
        {game.title.charAt(0)}
      </div>
    </div>
  </section>
{/key}
