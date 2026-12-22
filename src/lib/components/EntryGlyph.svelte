<script lang="ts">
  import Icon from './Icon.svelte';
  import folderIcon from '../../assets/folder.png';
  import { categoryIcon, fileCategory } from '../format';
  import type { Entry } from '../types';

  let {
    entry,
    thumb,
    customIcon,
    size = 30
  }: {
    entry: Entry;
    thumb?: string;
    customIcon?: { kind: 'builtin' | 'img'; value: string } | null;
    size?: number;
  } = $props();
</script>

{#if entry.kind === 'folder'}
  {#if customIcon}
    {#if customIcon.kind === 'img'}
      <img class="folder-glyph custom" src={customIcon.value} alt="" draggable="false" />
    {:else}
      <span class="type-icon custom-folder-glyph"><Icon name={customIcon.value} size={size} /></span>
    {/if}
  {:else}
    <img class="folder-glyph" src={folderIcon} alt="" draggable="false" />
  {/if}
{:else if thumb}
  <img src={thumb} alt="" draggable="false" />
{:else}
  <span class="type-icon type-{fileCategory(entry)}"><Icon name={categoryIcon(entry)} size={size} /></span>
{/if}
