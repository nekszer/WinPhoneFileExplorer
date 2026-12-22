<script lang="ts">
  import { onMount, tick } from 'svelte';
  import Icon from './Icon.svelte';
  import type { MenuItem } from '../types';

  let {
    items,
    x = 0,
    y = 0,
    title = '',
    onClose
  }: {
    items: MenuItem[];
    x?: number;
    y?: number;
    title?: string;
    onClose: () => void;
  } = $props();

  let menuEl: HTMLDivElement | undefined = $state();
  let left = $state(0);
  let top = $state(0);

  onMount(async () => {
    await tick();
    clampPosition();
    const first = menuEl?.querySelector<HTMLButtonElement>('button:not(:disabled)');
    first?.focus();
  });

  function clampPosition() {
    const w = menuEl?.offsetWidth ?? 260;
    const h = menuEl?.offsetHeight ?? 320;
    left = Math.max(8, Math.min(x, window.innerWidth - w - 8));
    top = Math.max(8, Math.min(y, window.innerHeight - h - 8));
  }

  function handleKey(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      onClose();
      return;
    }
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      const buttons = Array.from(
        menuEl?.querySelectorAll<HTMLButtonElement>('button:not(:disabled)') ?? []
      );
      if (buttons.length === 0) return;
      const current = buttons.indexOf(document.activeElement as HTMLButtonElement);
      const next =
        e.key === 'ArrowDown'
          ? (current + 1 + buttons.length) % buttons.length
          : (current - 1 + buttons.length) % buttons.length;
      buttons[next]?.focus();
    }
  }

  function run(item: MenuItem) {
    if (item.disabled) return;
    onClose();
    item.action();
  }
</script>

<button class="menu-backdrop" aria-label="Cerrar menú" onclick={onClose} oncontextmenu={(e) => { e.preventDefault(); onClose(); }}></button>
<div
  class="menu"
  bind:this={menuEl}
  role="menu"
  aria-label={title || 'Menú'}
  style={`left:${left}px; top:${top}px;`}
  onkeydown={handleKey}
  tabindex="-1"
>
  {#if title}<div class="menu-title">{title}</div>{/if}
  {#each items as item (item.id)}
    {#if item.separatorBefore}<div class="menu-separator" role="separator"></div>{/if}
    <button
      class="menu-item"
      class:danger={item.danger}
      role="menuitem"
      disabled={item.disabled}
      onclick={() => run(item)}
    >
      <span class="menu-check" aria-hidden="true">{#if item.checked}•{/if}</span>
      <span class="menu-icon">{#if item.icon}<Icon name={item.icon} size={18} />{/if}</span>
      <span class="menu-label">{item.label}</span>
      {#if item.shortcut}<span class="menu-shortcut">{item.shortcut}</span>{/if}
    </button>
  {/each}
</div>
