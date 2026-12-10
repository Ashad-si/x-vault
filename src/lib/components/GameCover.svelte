<script lang="ts">
  import { coverGradient } from "../mock";
  import type { GameEntry } from "../types";

  let { game, size = "md" }: { game: GameEntry; size?: "sm" | "md" | "lg" } = $props();

  const textSize = $derived(size === "sm" ? "text-lg" : size === "lg" ? "text-6xl" : "text-3xl");
</script>

<!-- Original gradient cover art (used until each game's official cover ships
     in the catalog). If a cover URL is present, the real image is used. -->
<div
  class="cover-img relative flex items-center justify-center overflow-hidden"
  style={game.coverUrl ? "" : `background: ${coverGradient(game.id)}`}
>
  {#if game.coverUrl}
    <img src={game.coverUrl} alt={game.title} class="h-full w-full object-cover" />
  {:else}
    <span class={`font-medium tracking-widest text-white/90 ${textSize}`}>{game.title.charAt(0)}</span>
    <span class="absolute bottom-1.5 left-2 right-2 truncate text-[11px] font-medium text-white/80">{game.title}</span>
  {/if}
</div>
