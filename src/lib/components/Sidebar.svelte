<script lang="ts">
  import { Download, Library, Settings as SettingsIcon, Store } from "lucide-svelte";
  import { catalog, downloads, goTo, library, openGame, runningGames, view } from "../store";
  import { launchGame } from "../api";
  import { coverGradient } from "../mock";
  import Logo from "./Logo.svelte";

  const nav = [
    { id: "store" as const, label: "Store", icon: Store },
    { id: "library" as const, label: "Library", icon: Library },
    { id: "downloads" as const, label: "Downloads", icon: Download },
    { id: "settings" as const, label: "Settings", icon: SettingsIcon },
  ];

  async function quickLaunch(gameId: string) {
    await launchGame(gameId);
    const games = await import("../api").then((m) => m.getRunningGames());
    runningGames.set(games);
  }
</script>

<aside class="flex w-[200px] shrink-0 flex-col bg-panel">
  <div class="flex justify-center px-4 pb-2 pt-4">
    <Logo />
  </div>

  <nav class="mt-2 flex flex-col gap-1 px-3">
    {#each nav as item}
      <button
        class="nav-item flex items-center gap-3 rounded-row px-3 py-2 text-left text-sm font-medium transition-colors duration-200 {$view === item.id
          ? 'bg-raised text-ink'
          : 'text-muted hover:bg-raised/60 hover:text-ink'}"
        onclick={() => goTo(item.id)}
      >
        <item.icon size={17} />
        {item.label}
      </button>
    {/each}
  </nav>

  <div class="mt-6 flex-1 overflow-y-auto px-3">
    <p class="px-2 text-[11px] font-medium uppercase tracking-[0.14em] text-muted">Quick Launch</p>
    <div class="mt-2 flex flex-col gap-1">
      {#each $library as game}
        {@const running = $runningGames.includes(game.gameId)}
        <button
          class="nav-item flex items-center gap-2.5 rounded-row px-2 py-1.5 text-left hover:bg-raised/60"
          onclick={() => quickLaunch(game.gameId)}
        >
          <span
            class="flex h-[34px] w-[34px] shrink-0 items-center justify-center rounded-row text-sm font-medium text-white/90 ring-2 {running
              ? 'ring-cyanx'
              : 'ring-transparent'}"
            style={`background: ${coverGradient(game.gameId)}`}
          >
            {game.title.charAt(0)}
          </span>
          <span class="min-w-0">
            <span class="block truncate text-[13px] font-medium text-ink">{game.title}</span>
            <span class="block text-[11px] {running ? 'text-cyanx' : 'text-muted'}">
              {running ? "Running" : "Installed"}
            </span>
          </span>
        </button>
      {/each}
      {#if $library.length === 0}
        <p class="px-2 py-1 text-xs text-muted">No games installed yet.</p>
      {/if}
    </div>
  </div>

  <div class="flex items-center p-4">
    <button
      class="btn-press relative flex h-[38px] w-[38px] items-center justify-center rounded-full bg-raised text-ink transition-colors duration-200 hover:bg-border"
      aria-label="Downloads"
      onclick={() => goTo("downloads")}
    >
      <Download size={17} />
      {#if $downloads.some((d) => d.status === "Downloading")}
        <span class="absolute right-0.5 top-0.5 h-2.5 w-2.5 rounded-full bg-cyanx ring-2 ring-panel"></span>
      {/if}
    </button>
  </div>
</aside>
