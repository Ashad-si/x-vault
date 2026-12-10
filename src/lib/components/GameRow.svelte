<script lang="ts">
  import type { GameEntry } from "../types";
  import GameCard from "./GameCard.svelte";

  let { title, games }: { title: string; games: GameEntry[] } = $props();
</script>

{#if games.length > 0}
  <section class="mt-8">
    <h2 class="text-base font-medium text-ink">{title}</h2>
    <div class="mt-3 flex gap-4 overflow-x-auto pb-2">
      {#each games as game, i}
        <GameCard {game} delay={i * 0.08} />
      {/each}
    </div>
  </section>
{/if}
