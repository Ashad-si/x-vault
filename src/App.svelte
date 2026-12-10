<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import Titlebar from "./lib/components/Titlebar.svelte";
  import Sidebar from "./lib/components/Sidebar.svelte";
  import Topbar from "./lib/components/Topbar.svelte";
  import HeroBanner from "./lib/components/HeroBanner.svelte";
  import FeaturedCarousel from "./lib/components/FeaturedCarousel.svelte";
  import GameRow from "./lib/components/GameRow.svelte";
  import GameCard from "./lib/components/GameCard.svelte";
  import GameDetail from "./lib/components/GameDetail.svelte";
  import LibraryView from "./lib/components/LibraryView.svelte";
  import DownloadsView from "./lib/components/DownloadsView.svelte";
  import SettingsView from "./lib/components/SettingsView.svelte";
  import Skeleton from "./lib/components/Skeleton.svelte";
  import { getCatalog, getDownloads, getLibrary, getRunningGames, getSettings, onDownloadProgress, refreshCatalog } from "./lib/api";
  import { catalog, catalogLoading, downloads, library, runningGames, searchQuery, selectedGame, settings, storeTab, view } from "./lib/store";

  let unlistenProgress: (() => void) | null = null;
  let runningPoll: ReturnType<typeof setInterval> | null = null;

  // Browse filters
  let genreFilter = $state("All");
  let licenseFilter = $state("All");
  let sizeFilter = $state("All");
  let installedOnly = $state(false);
  let sortBy = $state("name");

  const filtered = $derived.by(() => {
    const q = $searchQuery.trim().toLowerCase();
    const installed = new Set($library.map((g) => g.gameId));
    let list = $catalog.filter(
      (g) =>
        (q === "" ||
          g.title.toLowerCase().includes(q) ||
          g.description.toLowerCase().includes(q) ||
          g.genres.some((t) => t.toLowerCase().includes(q))) &&
        (genreFilter === "All" || g.genres.includes(genreFilter)) &&
        (licenseFilter === "All" || g.license === licenseFilter) &&
        (sizeFilter === "All" ||
          (sizeFilter === "Under 100 MB" && g.sizeBytes < 100_000_000) ||
          (sizeFilter === "100 MB – 1 GB" && g.sizeBytes >= 100_000_000 && g.sizeBytes < 1_000_000_000) ||
          (sizeFilter === "Over 1 GB" && g.sizeBytes >= 1_000_000_000)) &&
        (!installedOnly || installed.has(g.id)),
    );
    if (sortBy === "name") list = [...list].sort((a, b) => a.title.localeCompare(b.title));
    if (sortBy === "size-asc") list = [...list].sort((a, b) => a.sizeBytes - b.sizeBytes);
    if (sortBy === "size-desc") list = [...list].sort((a, b) => b.sizeBytes - a.sizeBytes);
    return list;
  });

  const genres = $derived(["All", ...new Set($catalog.flatMap((g) => g.genres))]);
  const licenses = $derived(["All", ...new Set($catalog.map((g) => g.license))]);

  onMount(async () => {
    catalogLoading.set(true);
    const [games, lib, dls, st, running] = await Promise.all([
      getCatalog(),
      getLibrary(),
      getDownloads(),
      getSettings(),
      getRunningGames(),
    ]);
    catalog.set(games);
    library.set(lib);
    downloads.set(dls);
    settings.set(st);
    runningGames.set(running);
    catalogLoading.set(false);

    // Startup refresh: pull the latest catalog from the remote URL (the
    // GitHub raw URL — link updates published from the admin panel land
    // there) and update the store when it arrives. On failure the
    // command falls back to the cached/bundled catalog, so this never
    // leaves the store empty.
    refreshCatalog().then((fresh) => catalog.set(fresh));

    unlistenProgress = await onDownloadProgress((d) => downloads.set(d));
    runningPoll = setInterval(async () => {
      runningGames.set(await getRunningGames());
    }, 5000);
  });

  onDestroy(() => {
    unlistenProgress?.();
    if (runningPoll) clearInterval(runningPoll);
  });
</script>

<div class="flex h-full flex-col bg-bg text-ink">
  <Titlebar />
  <div class="flex min-h-0 flex-1">
    <Sidebar />
    <main class="min-w-0 flex-1 overflow-y-auto">
      <Topbar />

      {#if $selectedGame}
        <div class="anim-fade-in">
          <GameDetail game={$selectedGame} />
        </div>
      {:else if $view === "store"}
        {#if $storeTab === "discover"}
          <div class="px-6 pb-8">
            {#if $catalogLoading}
              <div class="mt-4"><Skeleton kind="hero" /></div>
              <div class="mt-6"><Skeleton kind="row" /></div>
            {:else if $catalog.length > 0}
              <div class="mt-4"><HeroBanner game={$catalog[0]} /></div>
              <div class="mt-6"><FeaturedCarousel games={$catalog.slice(0, 5)} /></div>
              <GameRow title="Free and open source" games={$catalog} />
              <GameRow title="New releases" games={[...$catalog].slice(0, 4)} />
              <GameRow title="Most downloaded" games={[...$catalog].reverse().slice(0, 5)} />
            {:else}
              <p class="mt-8 text-sm text-muted">Catalog is empty — check for catalog updates in Settings.</p>
            {/if}
          </div>
        {:else if $storeTab === "browse"}
          <div class="flex gap-6 px-6 pb-8">
            <!-- Filter sidebar -->
            <aside class="mt-4 w-[200px] shrink-0 rounded-card border border-border/50 bg-panel p-4">
              <h2 class="text-sm font-medium">Filters</h2>
              <label class="mt-4 block text-xs text-muted" for="genre">Genre</label>
              <select id="genre" bind:value={genreFilter} class="mt-1 w-full rounded-btn border border-border bg-card px-2 py-1.5 text-sm focus:border-violet focus:outline-none">
                {#each genres as g}<option>{g}</option>{/each}
              </select>
              <label class="mt-3 block text-xs text-muted" for="license">License</label>
              <select id="license" bind:value={licenseFilter} class="mt-1 w-full rounded-btn border border-border bg-card px-2 py-1.5 text-sm focus:border-violet focus:outline-none">
                {#each licenses as l}<option>{l}</option>{/each}
              </select>
              <label class="mt-3 block text-xs text-muted" for="size">Size</label>
              <select id="size" bind:value={sizeFilter} class="mt-1 w-full rounded-btn border border-border bg-card px-2 py-1.5 text-sm focus:border-violet focus:outline-none">
                {#each ["All", "Under 100 MB", "100 MB – 1 GB", "Over 1 GB"] as s}<option>{s}</option>{/each}
              </select>
              <label class="mt-4 flex cursor-pointer items-center gap-2 text-sm">
                <input type="checkbox" bind:checked={installedOnly} class="h-4 w-4 accent-violet" /> Installed only
              </label>
              <label class="mt-4 block text-xs text-muted" for="sort">Sort by</label>
              <select id="sort" bind:value={sortBy} class="mt-1 w-full rounded-btn border border-border bg-card px-2 py-1.5 text-sm focus:border-violet focus:outline-none">
                <option value="name">Name (A–Z)</option>
                <option value="size-asc">Size (small first)</option>
                <option value="size-desc">Size (large first)</option>
              </select>
            </aside>

            <div class="mt-4 min-w-0 flex-1">
              {#if $catalogLoading}
                <Skeleton kind="row" />
              {:else if filtered.length === 0}
                <p class="text-sm text-muted">No games match those filters.</p>
              {:else}
                <div class="grid grid-cols-[repeat(auto-fill,minmax(190px,1fr))] gap-4">
                  {#each filtered as game, i}
                    <GameCard {game} delay={Math.min(i, 8) * 0.08} />
                  {/each}
                </div>
              {/if}
            </div>
          </div>
        {:else}
          <!-- News tab -->
          <div class="px-6 pb-8">
            <h1 class="pt-4 text-xl font-medium">News</h1>
            <div class="mt-4 flex flex-col gap-3">
              <article class="rounded-card border border-border/50 bg-panel p-5">
                <p class="text-xs text-cyanx">Dec 9, 2026</p>
                <h2 class="mt-1 text-base font-medium">Welcome to X Vault</h2>
                <p class="mt-1 text-sm leading-relaxed text-muted">
                  X Vault launches with eight free, open-source games — from OpenTTD to Veloren. Every game is legally redistributable, and developers can submit their own titles for the catalog.
                </p>
              </article>
              <article class="rounded-card border border-border/50 bg-panel p-5">
                <p class="text-xs text-cyanx">Dec 9, 2026</p>
                <h2 class="mt-1 text-base font-medium">How developer submissions work</h2>
                <p class="mt-1 text-sm leading-relaxed text-muted">
                  Developers submit their game with proof of ownership and a license that allows redistribution. Approved games are added to the catalog with an official torrent and their own cover art.
                </p>
              </article>
            </div>
          </div>
        {/if}
      {:else if $view === "library"}
        <LibraryView />
      {:else if $view === "downloads"}
        <DownloadsView />
      {:else if $view === "settings"}
        <SettingsView />
      {/if}
    </main>
  </div>
</div>
