<script lang="ts">
  let { kind = "card" }: { kind?: "card" | "hero" | "row" } = $props();
</script>

{#if kind === "hero"}
  <div class="skeleton h-[230px] w-full rounded-card"></div>
{:else if kind === "row"}
  <div class="flex gap-4">
    {#each Array(4) as _}
      <div class="skeleton h-[190px] w-[190px] shrink-0 rounded-card"></div>
    {/each}
  </div>
{:else}
  <div class="skeleton h-[190px] w-full rounded-card"></div>
{/if}
