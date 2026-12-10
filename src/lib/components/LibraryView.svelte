<script lang="ts">
  import { EllipsisVertical, FolderOpen, Play, RefreshCw, Trash2 } from "lucide-svelte";
  import { coverGradient } from "../mock";
  import { formatPlaytime } from "../types";
  import { catalog, library, openGame, runningGames } from "../store";
  import { getRunningGames, launchGame, openInstallFolder, stopGame, uninstallGame, verifyFiles } from "../api";

  let openMenu: string | null = $state(null);
  let notice = $state("");

  async function play(gameId: string) {
    await launchGame(gameId);
    runningGames.set(await getRunningGames());
  }

  async function remove(gameId: string, title: string) {
    await uninstallGame(gameId, true);
    library.update((l) => l.filter((g) => g.gameId !== gameId));
    notice = `${title} uninstalled.`;
    setTimeout(() => (notice = ""), 3000);
  }

  async function verify(gameId: string, title: string) {
    const ok = await verifyFiles(gameId);
    notice = ok ? `${title}: files verified.` : `${title}: files look damaged — reinstall.`;
    setTimeout(() => (notice = ""), 4000);
  }

  function lastPlayedLabel(iso: string | null): string {
    if (!iso) return "Never played";
    const d = new Date(iso);
    return `Last played ${d.toLocaleDateString(undefined, { month: "short", day: "numeric", year: "numeric" })}`;
  }
</script>

<div class="px-6 pb-8">
  <h1 class="pt-4 text-xl font-medium">Library</h1>
  {#if notice}
    <p class="anim-fade-in mt-2 text-sm text-cyanx">{notice}</p>
  {/if}

  {#if $library.length === 0}
    <div class="mt-8 rounded-card border border-border/50 bg-panel p-10 text-center">
      <p class="text-sm text-muted">Nothing installed yet — head to the Store and install a free game.</p>
    </div>
  {:else}
    <div class="mt-4 grid grid-cols-[repeat(auto-fill,minmax(210px,1fr))] gap-4">
      {#each $library as game, i}
        {@const entry = $catalog.find((g) => g.id === game.gameId)}
        {@const running = $runningGames.includes(game.gameId)}
        <div class="game-card anim-card-in overflow-hidden rounded-card border border-border/50 bg-card" style={`animation-delay: ${i * 0.08}s`}>
          <button class="relative block h-[130px] w-full overflow-hidden" onclick={() => entry && openGame(entry)}>
            <div class="cover-img flex h-full w-full items-center justify-center text-4xl font-medium text-white/90" style={`background: ${coverGradient(game.gameId)}`}>
              {game.title.charAt(0)}
            </div>
            {#if running}
              <span class="absolute left-2 top-2 rounded-full bg-cyanx px-2 py-0.5 text-[11px] font-medium text-black">Running</span>
            {/if}
          </button>
          <div class="p-3">
            <p class="truncate text-sm font-medium">{game.title}</p>
            <p class="mt-1 text-xs text-muted">{formatPlaytime(game.playtimeSeconds)} played · {lastPlayedLabel(game.lastPlayed)}</p>
            <div class="mt-3 flex items-center gap-2">
              <button
                class="btn-press flex flex-1 items-center justify-center gap-1.5 rounded-btn bg-violet px-3 py-2 text-[13px] font-medium text-white transition-colors duration-200 hover:bg-violet-hover"
                onclick={() => (running ? stopGame(game.gameId) : play(game.gameId))}
              >
                <Play size={14} /> {running ? "Stop" : "Play"}
              </button>
              <div class="relative">
                <button
                  class="btn-press flex h-8 w-8 items-center justify-center rounded-btn text-muted transition-colors duration-200 hover:bg-raised hover:text-ink"
                  aria-label="More options"
                  onclick={() => (openMenu = openMenu === game.gameId ? null : game.gameId)}
                >
                  <EllipsisVertical size={16} />
                </button>
                {#if openMenu === game.gameId}
                  <div class="absolute right-0 z-20 mt-1 w-44 overflow-hidden rounded-row border border-border bg-panel shadow-card">
                    <button class="flex w-full items-center gap-2 px-3 py-2 text-left text-[13px] text-ink transition-colors hover:bg-raised" onclick={() => { openInstallFolder(game.gameId); openMenu = null; }}>
                      <FolderOpen size={14} /> Open install folder
                    </button>
                    <button class="flex w-full items-center gap-2 px-3 py-2 text-left text-[13px] text-ink transition-colors hover:bg-raised" onclick={() => { verify(game.gameId, game.title); openMenu = null; }}>
                      <RefreshCw size={14} /> Verify files
                    </button>
                    <button class="flex w-full items-center gap-2 px-3 py-2 text-left text-[13px] text-red-400 transition-colors hover:bg-raised" onclick={() => { remove(game.gameId, game.title); openMenu = null; }}>
                      <Trash2 size={14} /> Uninstall
                    </button>
                  </div>
                {/if}
              </div>
            </div>
          </div>
        </div>
      {/each}
    </div>
  {/if}
</div>
