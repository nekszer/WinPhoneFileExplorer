<script lang="ts">
  import Icon from './Icon.svelte';
  import CustomIcon from './CustomIcon.svelte';
  import { formatSize } from '../format';
  import {
    KNOWN_ICONS,
    KNOWN_TITLES,
    type KnownLocation,
    type NetworkLocation,
    type VolumeInfo
  } from '../types';

  let {
    expanded,
    knownLocations,
    volumes,
    networkLocations,
    currentPath,
    locationKind,
    onToggle,
    onHome,
    onNavigate,
    onAddNetwork,
    onSettings,
    onClose,
    iconForVolume,
    iconForNetwork
  }: {
    expanded: boolean;
    knownLocations: KnownLocation[];
    volumes: VolumeInfo[];
    networkLocations: NetworkLocation[];
    currentPath: string | null;
    locationKind: string;
    onToggle: () => void;
    onHome: () => void;
    onNavigate: (path: string) => void;
    onAddNetwork: () => void;
    onSettings: () => void;
    onClose: () => void;
    iconForVolume: (vol: VolumeInfo) => { kind: 'builtin' | 'img'; value: string };
    iconForNetwork: (loc: NetworkLocation) => { kind: 'builtin' | 'img'; value: string };
  } = $props();

  function isActive(path: string): boolean {
    return !!currentPath && currentPath.toLowerCase() === path.toLowerCase();
  }

  function driveLetter(vol: VolumeInfo): string {
    const match = /^([A-Za-z]:)/.exec(vol.mountPath) ?? /^([A-Za-z]:)/.exec(vol.id);
    return match ? match[1].toUpperCase() : '';
  }
</script>

{#if expanded}
  <button class="sidebar-scrim" aria-label="Cerrar navegación" onclick={onClose}></button>
{/if}

<aside class="sidebar" class:expanded aria-label="Navegación">
  <button
    class="nav-item nav-toggle"
    onclick={onToggle}
    aria-label={expanded ? 'Colapsar menú' : 'Expandir menú'}
    aria-expanded={expanded}
    title={expanded ? 'Colapsar menú' : 'Expandir menú'}
  >
    <span class="nav-icon"><Icon name="menu" size={22} /></span>
    {#if expanded}<span class="nav-label">Menú</span>{/if}
  </button>

  <nav class="sidebar-nav">
    <button
      class="nav-item"
      class:active={locationKind === 'home'}
      title="Este equipo"
      aria-label="Este equipo"
      onclick={onHome}
    >
      <span class="nav-icon"><Icon name="home" size={22} /></span>
      {#if expanded}<span class="nav-label">Este equipo</span>{/if}
    </button>

    {#each knownLocations as loc}
      {@const title = KNOWN_TITLES[loc.titleKey] ?? loc.id}
      <button
        class="nav-item"
        class:active={isActive(loc.path)}
        title={title}
        aria-label={title}
        onclick={() => onNavigate(loc.path)}
      >
        <span class="nav-icon known"><Icon name={KNOWN_ICONS[loc.id] ?? 'folder'} size={22} /></span>
        {#if expanded}
          <span class="nav-label">
            {title}
            <small>{loc.path}</small>
          </span>
        {/if}
      </button>
    {/each}

    {#if expanded}
      <div class="nav-section">Dispositivos y unidades</div>
    {/if}

    {#each volumes as vol}
      <button
        class="nav-item"
        class:active={isActive(vol.mountPath)}
        title={vol.label}
        aria-label={`Unidad ${vol.label}`}
        onclick={() => onNavigate(vol.mountPath)}
      >
        <span class="nav-icon">
          {#if !expanded && driveLetter(vol)}
            <span class="rail-drive" aria-hidden="true">
              <CustomIcon view={iconForVolume(vol)} size={15} />
              <span>{driveLetter(vol)}</span>
            </span>
          {:else}
            <CustomIcon view={iconForVolume(vol)} size={22} />
          {/if}
        </span>
        {#if expanded}
          <span class="nav-label">
            {vol.label}
            <small>{formatSize(vol.freeBytes ?? 0)} libres de {formatSize(vol.totalBytes ?? 0)}</small>
          </span>
        {/if}
      </button>
    {/each}

    {#if expanded}
      <div class="nav-section">Red</div>
    {/if}

    {#each networkLocations as loc (loc.id)}
      <button
        class="nav-item"
        class:active={isActive(loc.path)}
        title={`${loc.name} — ${loc.path}`}
        aria-label={`Red ${loc.name}`}
        onclick={() => onNavigate(loc.path)}
      >
        <span class="nav-icon"><CustomIcon view={iconForNetwork(loc)} size={22} /></span>
        {#if expanded}
          <span class="nav-label">
            {loc.name}
            <small>{loc.path}</small>
          </span>
        {/if}
      </button>
    {/each}

    <button
      class="nav-item nav-add"
      title="Agregar ubicación de red"
      aria-label="Agregar ubicación de red"
      onclick={onAddNetwork}
    >
      <span class="nav-icon"><Icon name="plus" size={22} /></span>
      {#if expanded}<span class="nav-label">Agregar ubicación de red</span>{/if}
    </button>
  </nav>

  <div class="sidebar-footer">
    <button
      class="nav-item"
      class:active={locationKind === 'settings'}
      title="Configuración"
      aria-label="Configuración"
      onclick={onSettings}
    >
      <span class="nav-icon"><Icon name="settings" size={22} /></span>
      {#if expanded}<span class="nav-label">Configuración</span>{/if}
    </button>
  </div>
</aside>
