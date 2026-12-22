<script lang="ts">
  import Icon from './Icon.svelte';
  import type { MenuItem } from '../types';

  let {
    mode,
    selectedCount,
    hasClipboard,
    searchActive,
    jobActive,
    isHome,
    isArchive = false,
    secondaryItems,
    onSelectMode,
    onNewFolder,
    onPaste,
    onViewCycle,
    onViewMenu,
    onSearch,
    onCopy,
    onCut,
    onRename,
    onDelete
  }: {
    mode: 'normal' | 'selection';
    selectedCount: number;
    hasClipboard: boolean;
    searchActive: boolean;
    jobActive: boolean;
    isHome: boolean;
    isArchive?: boolean;
    secondaryItems: MenuItem[];
    onSelectMode: () => void;
    onNewFolder: () => void;
    onPaste: () => void;
    onViewCycle: () => void;
    onViewMenu: (anchor: HTMLElement) => void;
    onSearch: () => void;
    onCopy: () => void;
    onCut: () => void;
    onRename: () => void;
    onDelete: () => void;
  } = $props();

  let open = $state(false);

  // Al cambiar de modo (normal/selección) se colapsa como el CommandBar original.
  $effect(() => {
    mode;
    open = false;
  });

  $effect(() => {
    return () => clearViewPress();
  });

  function runPrimary(action: () => void) {
    open = false;
    action();
  }

  function runSecondary(item: MenuItem) {
    if (item.disabled) return;
    open = false;
    item.action();
  }

  // Botón Vista: clic = siguiente modo; long-press (o clic derecho) = opciones.
  let viewButtonEl: HTMLButtonElement | undefined = $state();
  let viewPressTimer: ReturnType<typeof setTimeout> | null = null;
  let viewPressStart: { x: number; y: number } | null = null;
  let viewLongPressAt = 0;

  function clearViewPress() {
    if (viewPressTimer) {
      clearTimeout(viewPressTimer);
      viewPressTimer = null;
    }
    viewPressStart = null;
  }

  function openViewOptions() {
    if (!viewButtonEl) return;
    open = false;
    onViewMenu(viewButtonEl);
  }

  function handleViewPointerDown(e: PointerEvent) {
    if (e.pointerType === 'mouse' && e.button !== 0) return;
    viewLongPressAt = 0;
    clearViewPress();
    viewPressStart = { x: e.clientX, y: e.clientY };
    viewPressTimer = setTimeout(() => {
      viewPressTimer = null;
      viewLongPressAt = Date.now();
      openViewOptions();
    }, 500);
  }

  function handleViewPointerMove(e: PointerEvent) {
    if (!viewPressStart) return;
    if (
      Math.abs(e.clientX - viewPressStart.x) > 10 ||
      Math.abs(e.clientY - viewPressStart.y) > 10
    ) {
      clearViewPress();
    }
  }

  function handleViewClick(e: MouseEvent) {
    if (viewLongPressAt && Date.now() - viewLongPressAt < 1200) {
      viewLongPressAt = 0;
      e.preventDefault();
      e.stopPropagation();
      return;
    }
    open = false;
    onViewCycle();
  }

  function handleViewContextMenu(e: MouseEvent) {
    e.preventDefault();
    clearViewPress();
    viewLongPressAt = Date.now();
    openViewOptions();
  }

  function handleWindowPointerDown(e: PointerEvent) {
    if (!open) return;
    const target = e.target as HTMLElement | null;
    if (target?.closest('.command-bar, .commandbar-overflow')) return;
    open = false;
  }

  function handleWindowKeydown(e: KeyboardEvent) {
    if (!open) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      open = false;
    }
  }
</script>

<svelte:window onpointerdown={handleWindowPointerDown} onkeydown={handleWindowKeydown} />

{#if open && secondaryItems.length > 0}
  <div class="commandbar-overflow" role="menu" aria-label="Más comandos">
    {#each secondaryItems as item (item.id)}
      {#if item.separatorBefore}<div class="menu-separator" role="separator"></div>{/if}
      <button
        class="overflow-item"
        class:danger={item.danger}
        role="menuitem"
        disabled={item.disabled}
        onclick={() => runSecondary(item)}
      >
        <span class="overflow-icon">{#if item.icon}<Icon name={item.icon} size={20} />{/if}</span>
        <span class="overflow-label">{item.label}</span>
        {#if item.checked}<span class="overflow-check">•</span>{/if}
        {#if item.shortcut}<span class="menu-shortcut">{item.shortcut}</span>{/if}
      </button>
    {/each}
  </div>
{/if}

<footer class="command-bar" class:open aria-label="Barra de comandos">
  {#if mode === 'normal'}
    <button class="cmd" onclick={() => runPrimary(onSelectMode)} disabled={isHome || isArchive} title="Seleccionar">
      <Icon name="select" size={22} /><span>Seleccionar</span>
    </button>
    <button class="cmd" onclick={() => runPrimary(onNewFolder)} disabled={isHome || isArchive || searchActive || jobActive} title="Nueva carpeta">
      <Icon name="folder-plus" size={22} /><span>Nueva carpeta</span>
    </button>
    <button class="cmd" onclick={() => runPrimary(onPaste)} disabled={!hasClipboard || isHome || isArchive || searchActive || jobActive} title="Pegar">
      <Icon name="paste" size={22} /><span>Pegar</span>
    </button>
    <button
      class="cmd"
      bind:this={viewButtonEl}
      onclick={handleViewClick}
      onpointerdown={handleViewPointerDown}
      onpointermove={handleViewPointerMove}
      onpointerup={clearViewPress}
      onpointercancel={clearViewPress}
      onpointerleave={clearViewPress}
      oncontextmenu={handleViewContextMenu}
      disabled={isHome}
      title="Cambiar vista (mantén presionado para ver opciones)"
      aria-label="Cambiar vista"
    >
      <Icon name="grid" size={22} /><span>Vista</span>
    </button>
    <button class="cmd" onclick={() => runPrimary(onSearch)} disabled={isHome || isArchive || searchActive} title="Buscar">
      <Icon name="search" size={22} /><span>Buscar</span>
    </button>
  {:else}
    <button class="cmd" onclick={() => runPrimary(onCopy)} disabled={selectedCount === 0} title="Copiar">
      <Icon name="copy" size={22} /><span>Copiar</span>
    </button>
    <button class="cmd" onclick={() => runPrimary(onCut)} disabled={selectedCount === 0} title="Cortar">
      <Icon name="cut" size={22} /><span>Cortar</span>
    </button>
    <button class="cmd" onclick={() => runPrimary(onRename)} disabled={selectedCount !== 1} title="Renombrar">
      <Icon name="rename" size={22} /><span>Renombrar</span>
    </button>
    <button class="cmd danger" onclick={() => runPrimary(onDelete)} disabled={selectedCount === 0 || jobActive} title="Eliminar">
      <Icon name="trash" size={22} /><span>Eliminar</span>
    </button>
  {/if}
  <button
    class="cmd cmd-more"
    class:active={open}
    onclick={() => (open = !open)}
    aria-label={open ? 'Cerrar más comandos' : 'Más comandos'}
    aria-expanded={open}
    title="Más"
  >
    <Icon name="more" size={22} />
  </button>
</footer>
