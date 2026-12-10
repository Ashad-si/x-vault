<script lang="ts">
  import { Bell, Bookmark, ChevronLeft, Search, SlidersHorizontal } from "lucide-svelte";
  import { searchQuery, storeTab, view } from "../store";

  const tabs = [
    { id: "discover" as const, label: "Discover" },
    { id: "browse" as const, label: "Browse" },
    { id: "news" as const, label: "News" },
  ];
</script>

<div class="flex items-center gap-4 px-6 pt-4">
  <button
    class="btn-press flex h-8 w-8 items-center justify-center rounded-full text-muted transition-colors duration-200 hover:bg-raised hover:text-ink"
    aria-label="Back"
    onclick={() => view.set("store")}
  >
    <ChevronLeft size={18} />
  </button>

  <div class="relative w-[320px]">
    <Search size={15} class="pointer-events-none absolute left-3.5 top-1/2 -translate-y-1/2 text-muted" />
    <input
      type="text"
      placeholder="Search games"
      bind:value={$searchQuery}
      class="h-9 w-full rounded-full border border-border bg-panel pl-9 pr-4 text-sm text-ink placeholder:text-muted focus:border-violet focus:outline-none"
    />
  </div>

  {#if $view === "store"}
    <div class="ml-2 flex gap-6">
      {#each tabs as tab}
        <button
          class="relative pb-1.5 text-sm font-medium transition-colors duration-200 {$storeTab === tab.id ? 'text-ink' : 'text-muted hover:text-ink'}"
          onclick={() => storeTab.set(tab.id)}
        >
          {tab.label}
          {#if $storeTab === tab.id}
            <span class="absolute -bottom-px left-0 h-[2px] w-full rounded-full bg-violet"></span>
          {/if}
        </button>
      {/each}
    </div>
  {/if}

  <div class="ml-auto flex items-center gap-1.5">
    <button class="btn-press flex h-9 w-9 items-center justify-center rounded-full text-muted transition-colors duration-200 hover:bg-raised hover:text-ink" aria-label="Wishlist">
      <Bookmark size={17} />
    </button>
    <button class="btn-press flex h-9 w-9 items-center justify-center rounded-full text-muted transition-colors duration-200 hover:bg-raised hover:text-ink" aria-label="Notifications">
      <Bell size={17} />
    </button>
    <button
      class="btn-press flex h-9 w-9 items-center justify-center rounded-full text-muted transition-colors duration-200 hover:bg-raised hover:text-ink"
      aria-label="Filters and settings"
      onclick={() => view.set("settings")}
    >
      <SlidersHorizontal size={17} />
    </button>
  </div>
</div>
