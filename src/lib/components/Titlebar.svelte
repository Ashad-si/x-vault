<script lang="ts">
  import { Minus, Square, X } from "lucide-svelte";

  async function windowAction(action: "minimize" | "maximize" | "close") {
    try {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      const win = getCurrentWindow();
      if (action === "minimize") await win.minimize();
      if (action === "maximize") await win.toggleMaximize();
      if (action === "close") await win.close();
    } catch {
      // Plain browser (UI-first dev): window controls are inert.
    }
  }
</script>

<!-- Custom frameless titlebar: the middle area is the drag region. -->
<header class="flex h-10 shrink-0 items-center justify-between bg-bg pl-4">
  <div data-tauri-drag-region class="flex h-full flex-1 items-center gap-2 text-[13px] font-medium text-muted">
    <img src="/logo.png" alt="" class="h-5 w-auto opacity-90" draggable="false" />
    <span>X Vault</span>
  </div>
  <div class="flex h-full items-center">
    <button
      class="btn-press flex h-full w-11 items-center justify-center text-muted transition-colors duration-200 hover:bg-raised hover:text-ink"
      aria-label="Minimize"
      onclick={() => windowAction("minimize")}
    >
      <Minus size={15} />
    </button>
    <button
      class="btn-press flex h-full w-11 items-center justify-center text-muted transition-colors duration-200 hover:bg-raised hover:text-ink"
      aria-label="Maximize"
      onclick={() => windowAction("maximize")}
    >
      <Square size={13} />
    </button>
    <button
      class="btn-press flex h-full w-11 items-center justify-center text-muted transition-colors duration-200 hover:bg-[#E81123] hover:text-white"
      aria-label="Close"
      onclick={() => windowAction("close")}
    >
      <X size={16} />
    </button>
  </div>
</header>
