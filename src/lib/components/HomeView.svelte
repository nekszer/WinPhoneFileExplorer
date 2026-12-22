<script lang="ts">
  import Icon from './Icon.svelte';
  import CustomIcon from './CustomIcon.svelte';
  import folderIcon from '../../assets/folder.png';
  import { formatSize } from '../format';
  import {
    KNOWN_TITLES,
    type KnownLocation,
    type NetworkLocation,
    type VolumeInfo
  } from '../types';

  let {
    knownLocations,
    volumes,
    networkLocations,
    onNavigate,
    onAddNetwork,
    iconForVolume,
    iconForNetwork,
    onEditVolumeIcon,
    onEditNetworkIcon
  }: {
    knownLocations: KnownLocation[];
    volumes: VolumeInfo[];
    networkLocations: NetworkLocation[];
    onNavigate: (path: string) => void;
    onAddNetwork: () => void;
    iconForVolume: (vol: VolumeInfo) => { kind: 'builtin' | 'img'; value: string };
    iconForNetwork: (loc: NetworkLocation) => { kind: 'builtin' | 'img'; value: string };
    onEditVolumeIcon: (vol: VolumeInfo) => void;
    onEditNetworkIcon: (loc: NetworkLocation) => void;
  } = $props();

  function usedPercent(vol: VolumeInfo): number {
    if (!vol.totalBytes || vol.freeBytes === null) return 0;
    const used = vol.totalBytes - vol.freeBytes;
    return Math.max(0, Math.min(100, Math.round((used / vol.totalBytes) * 100)));
  }
</script>

<div class="home-view">
  <section class="home-section">
    <h2>Carpetas</h2>
    <div class="known-grid">
      {#each knownLocations as loc}
        {@const title = KNOWN_TITLES[loc.titleKey] ?? loc.id}
        <button class="known-card" onclick={() => onNavigate(loc.path)} title={loc.path}>
          <span class="known-folder"><img class="known-folder-img" src={folderIcon} alt="" draggable="false" /></span>
          <span class="known-text">
            <span class="known-name">{title}</span>
            <span class="known-path">{loc.path}</span>
          </span>
        </button>
      {/each}
      {#if knownLocations.length === 0}
        <div class="muted">No hay carpetas conocidas disponibles.</div>
      {/if}
    </div>
  </section>

  <section class="home-section">
    <h2>Dispositivos y unidades</h2>
    <div class="volume-list">
      {#each volumes as vol}
        <div class="volume-row">
          <button class="volume-main-button" onclick={() => onNavigate(vol.mountPath)}>
            <span class="volume-icon"><CustomIcon view={iconForVolume(vol)} size={34} /></span>
            <span class="volume-main">
              <span class="volume-title">
                {vol.label} <span class="muted">{vol.mountPath}</span>
              </span>
              <span class="volume-bar"><span class="volume-fill" style={`width:${usedPercent(vol)}%`}></span></span>
              <span class="volume-sub">
                {formatSize(vol.freeBytes ?? 0)} libres de {formatSize(vol.totalBytes ?? 0)}
              </span>
            </span>
          </button>
          <button
            class="icon-btn volume-edit"
            onclick={() => onEditVolumeIcon(vol)}
            aria-label={`Cambiar icono de ${vol.label}`}
            title="Cambiar icono"
          >
            <Icon name="edit" size={18} />
          </button>
        </div>
      {/each}
      {#if volumes.length === 0}
        <div class="muted">No se encontraron unidades locales.</div>
      {/if}
    </div>
  </section>

  <section class="home-section">
    <h2>Red</h2>
    <div class="known-grid">
      {#each networkLocations as loc (loc.id)}
        <div class="known-card network-card">
          <button class="known-card-main" onclick={() => onNavigate(loc.path)} title={loc.path}>
            <span class="network-folder"><CustomIcon view={iconForNetwork(loc)} size={42} /></span>
            <span class="known-text">
              <span class="known-name">{loc.name}</span>
              <span class="known-path">{loc.path}</span>
            </span>
          </button>
          <button
            class="icon-btn network-edit"
            onclick={() => onEditNetworkIcon(loc)}
            aria-label={`Cambiar icono de ${loc.name}`}
            title="Cambiar icono"
          >
            <Icon name="edit" size={18} />
          </button>
        </div>
      {/each}
      <button class="known-card add-network" onclick={onAddNetwork}>
        <span class="network-folder add"><Icon name="plus" size={38} /></span>
        <span class="known-text">
          <span class="known-name">Agregar ubicación de red</span>
          <span class="known-path">\\servidor\recurso</span>
        </span>
      </button>
    </div>
  </section>
</div>
