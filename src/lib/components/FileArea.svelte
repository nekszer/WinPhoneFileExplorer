<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from './Icon.svelte';
  import EntryGlyph from './EntryGlyph.svelte';
  import {
    displayName,
    fileCategory,
    formatDate,
    formatSize,
    typeLabel
  } from '../format';
  import type {
    AppError,
    Entry,
    SortDirection,
    SortKey,
    ViewMode
  } from '../types';

  let {
    entries,
    viewMode,
    loading,
    error,
    searchActive,
    searchLoading,
    searchDone,
    searchTruncated,
    searchQuery,
    searchSkipped,
    showExtensions,
    selected,
    cutPaths,
    selectionMode,
    activeIndex,
    thumbMap,
    resetToken,
    sortKey,
    sortDirection,
    onOpen,
    onActivate,
    onContextMenu,
    onNeedThumb,
    onRetry,
    onNewFolder,
    onKeydown,
    onActiveChange,
    onBackgroundContextMenu,
    onMarqueeSelect,
    onSortHeader,
    iconForFolder,
    errorTitle = 'No se pudo abrir esta carpeta'
  }: {
    entries: Entry[];
    viewMode: ViewMode;
    loading: boolean;
    error: AppError | null;
    searchActive: boolean;
    searchLoading: boolean;
    searchDone: boolean;
    searchTruncated: boolean;
    searchQuery: string;
    searchSkipped: number;
    showExtensions: boolean;
    selected: Set<string>;
    cutPaths: Set<string>;
    selectionMode: boolean;
    activeIndex: number;
    thumbMap: Record<string, string>;
    resetToken: string;
    sortKey: SortKey;
    sortDirection: SortDirection;
    onOpen: (entry: Entry) => void;
    onActivate: (entry: Entry, index: number, event: MouseEvent | PointerEvent) => void;
    onContextMenu: (entry: Entry, index: number, x: number, y: number) => void;
    onNeedThumb: (entry: Entry) => void;
    onRetry: () => void;
    onNewFolder: () => void;
    onKeydown: (e: KeyboardEvent) => void;
    onActiveChange: (index: number) => void;
    onBackgroundContextMenu: (x: number, y: number) => void;
    onMarqueeSelect: (paths: string[], additive: boolean) => void;
    onSortHeader: (key: SortKey) => void;
    iconForFolder: (path: string) => { kind: 'builtin' | 'img'; value: string } | null;
    errorTitle?: string;
  } = $props();

  let viewportEl: HTMLDivElement | undefined = $state();
  let width = $state(900);
  let height = $state(600);
  let scrollTop = $state(0);
  let lastReset = '';

  let pressTimer: ReturnType<typeof setTimeout> | null = null;
  let pressStart: { x: number; y: number } | null = null;
  let longPressFired = false;
  let suppressClickUntil = 0;

  let marqueeActive = false;
  let marqueeAdditive = false;
  let marqueePointerId: number | null = null;
  let marquee = $state<{ x1: number; y1: number; x2: number; y2: number } | null>(null);

  function clearPress() {
    if (pressTimer) {
      clearTimeout(pressTimer);
      pressTimer = null;
    }
    pressStart = null;
  }

  function handlePointerDown(e: PointerEvent, entry: Entry, index: number) {
    if (e.pointerType === 'mouse') return;
    longPressFired = false;
    pressStart = { x: e.clientX, y: e.clientY };
    const sx = e.clientX;
    const sy = e.clientY;
    clearPress();
    pressStart = { x: sx, y: sy };
    pressTimer = setTimeout(() => {
      longPressFired = true;
      suppressClickUntil = Date.now() + 700;
      clearPress();
      onContextMenu(entry, index, sx, sy);
    }, 500);
  }

  function handlePointerMove(e: PointerEvent) {
    if (!pressStart) return;
    const dx = e.clientX - pressStart.x;
    const dy = e.clientY - pressStart.y;
    if (Math.abs(dx) > 10 || Math.abs(dy) > 10) clearPress();
  }

  function handlePointerEnd() {
    clearPress();
  }

  function handleClick(e: MouseEvent, entry: Entry, index: number) {
    if (Date.now() < suppressClickUntil) {
      e.preventDefault();
      e.stopPropagation();
      return;
    }
    onActivate(entry, index, e);
  }

  function handleDoubleClick(e: MouseEvent, entry: Entry) {
    if (Date.now() < suppressClickUntil || selectionMode) return;
    e.preventDefault();
    e.stopPropagation();
    onOpen(entry);
  }

  // ---------------- Selección por arrastre (marquee) ----------------

  function handleBgPointerDown(e: PointerEvent) {
    if (e.button !== 0 || e.pointerType !== 'mouse') return;
    const target = e.target as HTMLElement | null;
    if (target?.closest('.file-row, .grid-item, .file-tile, .file-content-card, .details-row, button, input, a')) {
      return;
    }
    marqueeActive = true;
    marqueeAdditive = e.ctrlKey || e.metaKey;
    marqueePointerId = e.pointerId;
    marquee = { x1: e.clientX, y1: e.clientY, x2: e.clientX, y2: e.clientY };
    try {
      viewportEl?.setPointerCapture(e.pointerId);
    } catch {
      // El contenedor aún no puede capturar el puntero.
    }
  }

  function handleBgPointerMove(e: PointerEvent) {
    if (!marqueeActive || !marquee) return;
    marquee = { ...marquee, x2: e.clientX, y2: e.clientY };
  }

  function finishMarquee(e: PointerEvent) {
    if (!marqueeActive || !marquee) return;
    const rect = {
      left: Math.min(marquee.x1, marquee.x2),
      top: Math.min(marquee.y1, marquee.y2),
      right: Math.max(marquee.x1, marquee.x2),
      bottom: Math.max(marquee.y1, marquee.y2)
    };
    const additive = marqueeAdditive;
    marqueeActive = false;
    marquee = null;
    if (marqueePointerId !== null) {
      try {
        viewportEl?.releasePointerCapture(marqueePointerId);
      } catch {
        // Ignorar si ya no tenía captura.
      }
      marqueePointerId = null;
    }
    const moved = rect.right - rect.left > 4 || rect.bottom - rect.top > 4;
    if (!moved) {
      onMarqueeSelect([], additive);
      return;
    }
    const paths: string[] = [];
    const nodes = viewportEl?.querySelectorAll<HTMLElement>('[data-index]') ?? [];
    nodes.forEach((node) => {
      const r = node.getBoundingClientRect();
      const intersects = r.right > rect.left && r.left < rect.right && r.bottom > rect.top && r.top < rect.bottom;
      if (intersects) {
        const idx = Number(node.dataset.index);
        const entry = entries[idx];
        if (entry && !paths.includes(entry.path)) paths.push(entry.path);
      }
    });
    onMarqueeSelect(paths, additive);
  }

  function marqueeStyle(): string {
    if (!marquee) return '';
    const left = Math.min(marquee.x1, marquee.x2);
    const top = Math.min(marquee.y1, marquee.y2);
    const w = Math.abs(marquee.x2 - marquee.x1);
    const h = Math.abs(marquee.y2 - marquee.y1);
    return `left:${left}px; top:${top}px; width:${w}px; height:${h}px;`;
  }

  // ---------------- Geometría / virtualización ----------------

  type Layout = 'grid' | 'list' | 'details' | 'tiles' | 'content';

  let layout = $derived.by<Layout>(() => {
    if (viewMode === 'details') return 'details';
    if (viewMode === 'list') return 'list';
    if (viewMode === 'tiles') return 'tiles';
    if (viewMode === 'content') return 'content';
    return 'grid';
  });

  let gridCfg = $derived.by(() => {
    switch (viewMode) {
      case 'icons-xl':
        return { minCell: 210, gap: 16, caption: 56, cls: 'xl' };
      case 'icons-lg':
        return { minCell: 156, gap: 16, caption: 50, cls: 'lg' };
      case 'icons-sm':
        return { minCell: 78, gap: 10, caption: 38, cls: 'sm' };
      default:
        return { minCell: 116, gap: 12, caption: 44, cls: 'md' };
    }
  });

  let cols = $derived.by(() => {
    if (layout === 'details') return 1;
    const avail = Math.max(1, width - 24);
    if (layout === 'grid') {
      return Math.max(1, Math.floor((avail + gridCfg.gap) / (gridCfg.minCell + gridCfg.gap)));
    }
    if (layout === 'tiles') {
      const gap = 10;
      return Math.max(1, Math.floor((avail + gap) / (224 + gap)));
    }
    if (layout === 'content') {
      const gap = 10;
      return Math.max(1, Math.floor((avail + gap) / (292 + gap)));
    }
    return width >= 1260 ? 3 : width >= 760 ? 2 : 1;
  });

  let cellWidth = $derived.by(() => {
    if (layout !== 'grid') return 0;
    const avail = Math.max(1, width - 24);
    return Math.max(56, (avail - gridCfg.gap * (cols - 1)) / cols);
  });

  let rowHeight = $derived.by(() => {
    if (layout === 'grid') return cellWidth + gridCfg.caption;
    if (layout === 'details') return 32;
    if (layout === 'tiles') return 72;
    if (layout === 'content') return 82;
    return 68;
  });

  let rowCount = $derived(Math.max(1, Math.ceil(entries.length / cols)));
  let startRow = $derived(Math.max(0, Math.floor(scrollTop / rowHeight) - 3));
  let visibleRows = $derived(Math.ceil(height / rowHeight) + 6);
  let endRow = $derived(Math.min(rowCount, startRow + visibleRows));

  let visibleItems = $derived.by(() => {
    const out: { entry: Entry; index: number }[] = [];
    for (let r = startRow; r < endRow; r++) {
      for (let c = 0; c < cols; c++) {
        const index = r * cols + c;
        if (index < entries.length) out.push({ entry: entries[index], index });
      }
    }
    return out;
  });

  $effect(() => {
    if (resetToken !== lastReset) {
      lastReset = resetToken;
      scrollTop = 0;
      if (viewportEl) viewportEl.scrollTop = 0;
    }
  });

  $effect(() => {
    // En Lista y Detalles solo se muestran iconos de tipo, no miniaturas ni contenido.
    if (layout === 'list' || layout === 'details') return;
    for (const item of visibleItems) {
      const e = item.entry;
      if (e.kind === 'file' && fileCategory(e) === 'image' && !thumbMap[e.path]) {
        onNeedThumb(e);
      }
    }
  });

  $effect(() => {
    const idx = activeIndex;
    if (idx < 0 || !viewportEl) return;
    const row = Math.floor(idx / cols);
    const y = row * rowHeight;
    const viewportHeight = viewportEl.clientHeight;
    if (y < viewportEl.scrollTop) {
      viewportEl.scrollTop = y;
    } else if (y + rowHeight > viewportEl.scrollTop + viewportHeight) {
      viewportEl.scrollTop = y - viewportHeight + rowHeight;
    }
  });

  onMount(() => {
    if (!viewportEl) return;
    const update = () => {
      if (!viewportEl) return;
      width = viewportEl.clientWidth;
      height = viewportEl.clientHeight;
    };
    update();
    const ro = new ResizeObserver(update);
    ro.observe(viewportEl);
    return () => {
      ro.disconnect();
      clearPress();
    };
  });

  function handleScroll(e: Event) {
    scrollTop = (e.currentTarget as HTMLDivElement).scrollTop;
  }

  function handleAreaKeydown(e: KeyboardEvent) {
    const navKeys = ['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'Home', 'End'];
    if (navKeys.includes(e.key) && entries.length > 0) {
      e.preventDefault();
      const cur = activeIndex < 0 ? 0 : activeIndex;
      let next = cur;
      if (e.key === 'ArrowRight') next = Math.min(entries.length - 1, cur + 1);
      else if (e.key === 'ArrowLeft') next = Math.max(0, cur - 1);
      else if (e.key === 'ArrowDown') next = Math.min(entries.length - 1, cur + cols);
      else if (e.key === 'ArrowUp') next = Math.max(0, cur - cols);
      else if (e.key === 'Home') next = 0;
      else if (e.key === 'End') next = entries.length - 1;
      onActiveChange(next);
      return;
    }
    onKeydown(e);
  }

  function handleContainerContextMenu(e: MouseEvent) {
    const target = e.target as HTMLElement | null;
    if (target?.closest('.file-row, .grid-item, .file-tile, .file-content-card, .details-row')) return;
    e.preventDefault();
    onBackgroundContextMenu(e.clientX, e.clientY);
  }

  function thumbFor(e: Entry): string | undefined {
    return thumbMap[e.path];
  }

  function isCut(e: Entry): boolean {
    return cutPaths.has(e.path);
  }

  function isImage(e: Entry): boolean {
    return e.kind === 'file' && fileCategory(e) === 'image';
  }

  function folderCustomIcon(e: Entry) {
    return e.kind === 'folder' ? iconForFolder(e.path) : null;
  }

  function itemClasses(e: Entry, index: number, extra: string) {
    return [
      extra,
      selected.has(e.path) ? 'selected' : '',
      isCut(e) ? 'cut' : '',
      activeIndex === index ? 'active' : '',
      e.isHidden ? 'is-hidden' : ''
    ]
      .filter(Boolean)
      .join(' ');
  }

  function sortArrow(key: SortKey): string {
    if (sortKey !== key) return '';
    return sortDirection === 'asc' ? ' ▲' : ' ▼';
  }
</script>

<div
  class="file-area view-{viewMode}"
  onkeydown={handleAreaKeydown}
  oncontextmenu={handleContainerContextMenu}
  tabindex="0"
  role="listbox"
  aria-label={searchActive ? 'Resultados de búsqueda' : 'Archivos y carpetas'}
  aria-multiselectable="true"
>
  {#if layout === 'details' && !(loading && entries.length === 0) && !error && entries.length > 0}
    <div class="details-header" role="row">
      <button class="details-col col-name" onclick={() => onSortHeader('name')}>Nombre{sortArrow('name')}</button>
      <button class="details-col col-date" onclick={() => onSortHeader('dateModified')}>Fecha de modificación{sortArrow('dateModified')}</button>
      <button class="details-col col-type" onclick={() => onSortHeader('type')}>Tipo{sortArrow('type')}</button>
      <button class="details-col col-size" onclick={() => onSortHeader('size')}>Tamaño{sortArrow('size')}</button>
    </div>
  {/if}

  <div
    class="file-scroll"
    bind:this={viewportEl}
    onscroll={handleScroll}
    onpointerdown={handleBgPointerDown}
    onpointermove={handleBgPointerMove}
    onpointerup={finishMarquee}
    onpointercancel={finishMarquee}
  >
  {#if loading && entries.length === 0}
    <div class="state loading-state" role="status" aria-live="polite">
      <div class="skeleton-list">
        {#each Array(8) as _}
          <div class="skeleton-row"><span class="skeleton-block small"></span><span class="skeleton-block wide"></span></div>
        {/each}
      </div>
    </div>
  {:else if error}
    <div class="state error-state" role="alert">
      <div class="state-icon"><Icon name="info" size={42} /></div>
      <h3>{errorTitle}</h3>
      <p>{error.message}</p>
      {#if error.detail}
        <details class="error-detail">
          <summary>Detalle técnico</summary>
          <code>{error.detail}</code>
        </details>
      {/if}
      <button class="btn primary" onclick={onRetry}>Reintentar</button>
    </div>
  {:else if entries.length === 0}
    {#if searchActive}
      {#if !searchQuery.trim()}
        <div class="state empty-state">
          <div class="state-icon"><Icon name="search" size={44} /></div>
          <h3>Escribe para buscar en esta carpeta</h3>
          <p class="muted">Se buscará por nombre en esta carpeta y sus subcarpetas.</p>
        </div>
      {:else if searchLoading && !searchDone}
        <div class="state loading-state" role="status">
          <Icon name="spinner" size={34} class="spin" />
          <p>Buscando…</p>
        </div>
      {:else if searchDone}
        <div class="state empty-state">
          <div class="state-icon"><Icon name="search" size={44} /></div>
          <h3>No se encontraron resultados para «{searchQuery}»</h3>
          {#if searchSkipped > 0}
            <p class="muted">{searchSkipped} carpetas no se pudieron leer.</p>
          {/if}
        </div>
      {/if}
    {:else}
      <div class="state empty-state">
        <div class="state-icon"><Icon name="folder" size={48} /></div>
        <h3>Esta carpeta está vacía</h3>
        <button class="btn primary" onclick={onNewFolder}><Icon name="folder-plus" size={18} /> Nueva carpeta</button>
      </div>
    {/if}
  {:else}
    {#if searchActive && searchLoading}
      <div class="search-progress"><span class="search-progress-bar"></span></div>
    {/if}

    <div class="virtual-space" style={`height:${rowCount * rowHeight}px`}>
      <div
        class="virtual-rows layout-{layout}"
        class:grid-rows={layout === 'grid'}
        style={`top:${startRow * rowHeight}px; grid-template-columns: repeat(${cols}, minmax(0, 1fr)); ${layout === 'grid' ? `gap: 0 ${gridCfg.gap}px;` : ''}`}
      >
        {#each visibleItems as item (item.entry.path)}
          {@const e = item.entry}
          {#if layout === 'list'}
            <div
              class={itemClasses(e, item.index, 'file-row')}
              role="option"
              aria-selected={selected.has(e.path)}
              data-index={item.index}
              style={`height:${rowHeight}px`}
              onclick={(ev) => handleClick(ev, e, item.index)}
              ondblclick={(ev) => handleDoubleClick(ev, e)}
              oncontextmenu={(ev) => {
                ev.preventDefault();
                onContextMenu(e, item.index, ev.clientX, ev.clientY);
              }}
              onpointerdown={(ev) => handlePointerDown(ev, e, item.index)}
              onpointermove={handlePointerMove}
              onpointerup={handlePointerEnd}
              onpointercancel={handlePointerEnd}
            >
              <div class="row-thumb" class:folder-thumb={e.kind === 'folder'}>
                <EntryGlyph
                  entry={e}
                  customIcon={folderCustomIcon(e)}
                  size={30}
                />
              </div>
              <div class="row-text">
                <div class="row-name">{displayName(e, showExtensions)}</div>
                <div class="row-meta">
                  {#if searchActive}<span class="row-path">{e.path}</span>{/if}
                  <span>{formatDate(e.modifiedMs)}</span>
                  <span>{e.kind === 'folder' ? 'Carpeta' : formatSize(e.sizeBytes)}</span>
                </div>
              </div>
              {#if selectionMode}
                <span class="checkbox" class:checked={selected.has(e.path)}>
                  {#if selected.has(e.path)}<Icon name="check" size={14} />{/if}
                </span>
              {/if}
            </div>
          {:else if layout === 'grid'}
            <div
              class={itemClasses(e, item.index, `grid-item grid-${gridCfg.cls}`)}
              role="option"
              aria-selected={selected.has(e.path)}
              data-index={item.index}
              style={`height:${rowHeight}px`}
              onclick={(ev) => handleClick(ev, e, item.index)}
              ondblclick={(ev) => handleDoubleClick(ev, e)}
              oncontextmenu={(ev) => {
                ev.preventDefault();
                onContextMenu(e, item.index, ev.clientX, ev.clientY);
              }}
              onpointerdown={(ev) => handlePointerDown(ev, e, item.index)}
              onpointermove={handlePointerMove}
              onpointerup={handlePointerEnd}
              onpointercancel={handlePointerEnd}
            >
              <div class="grid-thumb" class:folder-thumb={e.kind === 'folder'} style={`height:${cellWidth}px`}>
                <EntryGlyph
                  entry={e}
                  thumb={isImage(e) ? thumbFor(e) : undefined}
                  customIcon={folderCustomIcon(e)}
                  size={Math.max(20, Math.min(72, cellWidth * 0.42))}
                />
                {#if selectionMode}
                  <span class="checkbox grid-checkbox" class:checked={selected.has(e.path)}>
                    {#if selected.has(e.path)}<Icon name="check" size={14} />{/if}
                  </span>
                {/if}
              </div>
              <div class="grid-caption">{displayName(e, showExtensions)}</div>
            </div>
          {:else if layout === 'tiles'}
            <div
              class={itemClasses(e, item.index, 'file-tile')}
              role="option"
              aria-selected={selected.has(e.path)}
              data-index={item.index}
              style={`height:${rowHeight - 4}px`}
              onclick={(ev) => handleClick(ev, e, item.index)}
              ondblclick={(ev) => handleDoubleClick(ev, e)}
              oncontextmenu={(ev) => {
                ev.preventDefault();
                onContextMenu(e, item.index, ev.clientX, ev.clientY);
              }}
              onpointerdown={(ev) => handlePointerDown(ev, e, item.index)}
              onpointermove={handlePointerMove}
              onpointerup={handlePointerEnd}
              onpointercancel={handlePointerEnd}
            >
              <div class="tile-thumb" class:folder-thumb={e.kind === 'folder'}>
                <EntryGlyph
                  entry={e}
                  thumb={isImage(e) ? thumbFor(e) : undefined}
                  customIcon={folderCustomIcon(e)}
                  size={34}
                />
              </div>
              <div class="row-text">
                <div class="row-name">{displayName(e, showExtensions)}</div>
                <div class="row-meta">
                  {#if searchActive}<span class="row-path">{e.path}</span>{/if}
                  <span>{typeLabel(e)}</span>
                </div>
              </div>
              {#if selectionMode}
                <span class="checkbox" class:checked={selected.has(e.path)}>
                  {#if selected.has(e.path)}<Icon name="check" size={14} />{/if}
                </span>
              {/if}
            </div>
          {:else if layout === 'content'}
            <div
              class={itemClasses(e, item.index, 'file-content-card')}
              role="option"
              aria-selected={selected.has(e.path)}
              data-index={item.index}
              style={`height:${rowHeight - 6}px`}
              onclick={(ev) => handleClick(ev, e, item.index)}
              ondblclick={(ev) => handleDoubleClick(ev, e)}
              oncontextmenu={(ev) => {
                ev.preventDefault();
                onContextMenu(e, item.index, ev.clientX, ev.clientY);
              }}
              onpointerdown={(ev) => handlePointerDown(ev, e, item.index)}
              onpointermove={handlePointerMove}
              onpointerup={handlePointerEnd}
              onpointercancel={handlePointerEnd}
            >
              <div class="content-thumb" class:folder-thumb={e.kind === 'folder'}>
                <EntryGlyph
                  entry={e}
                  thumb={isImage(e) ? thumbFor(e) : undefined}
                  customIcon={folderCustomIcon(e)}
                  size={34}
                />
              </div>
              <div class="row-text">
                <div class="row-name">{displayName(e, showExtensions)}</div>
                <div class="row-meta">
                  <span>{typeLabel(e)}</span>
                  <span>{e.kind === 'folder' ? '' : formatSize(e.sizeBytes)}</span>
                </div>
                <div class="row-meta">
                  {#if searchActive}<span class="row-path">{e.path}</span>{:else}<span>{formatDate(e.modifiedMs)}</span>{/if}
                </div>
              </div>
              {#if selectionMode}
                <span class="checkbox" class:checked={selected.has(e.path)}>
                  {#if selected.has(e.path)}<Icon name="check" size={14} />{/if}
                </span>
              {/if}
            </div>
          {:else if layout === 'details'}
            <div
              class={itemClasses(e, item.index, 'details-row')}
              role="option"
              aria-selected={selected.has(e.path)}
              data-index={item.index}
              style={`height:${rowHeight}px`}
              onclick={(ev) => handleClick(ev, e, item.index)}
              ondblclick={(ev) => handleDoubleClick(ev, e)}
              oncontextmenu={(ev) => {
                ev.preventDefault();
                onContextMenu(e, item.index, ev.clientX, ev.clientY);
              }}
              onpointerdown={(ev) => handlePointerDown(ev, e, item.index)}
              onpointermove={handlePointerMove}
              onpointerup={handlePointerEnd}
              onpointercancel={handlePointerEnd}
            >
              <span class="details-col col-name">
                <EntryGlyph
                  entry={e}
                  customIcon={folderCustomIcon(e)}
                  size={17}
                />
                <span class="details-name">{displayName(e, showExtensions)}</span>
              </span>
              <span class="details-col col-date">{formatDate(e.modifiedMs)}</span>
              <span class="details-col col-type">{typeLabel(e)}</span>
              <span class="details-col col-size">{e.kind === 'folder' ? '' : formatSize(e.sizeBytes)}</span>
            </div>
          {/if}
        {/each}
      </div>
    </div>
    {#if searchTruncated}
      <div class="search-footer">Mostrando los primeros 500 resultados. Afina la búsqueda.</div>
    {/if}
  {/if}
  </div>

  {#if marquee}
    <div class="selection-marquee" style={marqueeStyle()}></div>
  {/if}
</div>
