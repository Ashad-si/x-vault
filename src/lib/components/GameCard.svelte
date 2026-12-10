<script lang="ts">
  import { formatBytes } from "../types";
  import type { GameEntry } from "../types";
  import { openGame } from "../store";
  import GameCover from "./GameCover.svelte";

  let { game, delay = 0 }: { game: GameEntry; delay?: number } = $props();
</script>

<!-- Store card: cover, title, license badge, size, "Free". Fades in and
     rises 16px with a stagger on load; lifts 5px and zooms the cover on hover. -->
<button
  class="game-card anim-card-in w-[190px] shrink-0 overflow-hidden rounded-card border border-border/50 bg-card text-left"
  style={`animation-delay: ${delay}s`}
  onclick={() => openGame(game)}
>
  <div class="h-[110px] overflow-hidden">
    <GameCover {game} />
  </div>
  <div class="p-3">
    <p class="truncate text-sm font-medium text-ink">{game.title}</p>
    <div class="mt-1.5 flex items-center gap-2 text-[11px] text-muted">
      <span class="rounded bg-raised px-1.5 py-0.5 font-medium">{game.license}</span>
      <span>{formatBytes(game.sizeBytes)}</span>
    </div>
    <p class="mt-2 text-xs font-medium text-cyanx">Free</p>
  </div>
</button>
