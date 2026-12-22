<script lang="ts">
  import Icon from './Icon.svelte';
  import type { AppInfo, Settings, SettingsPatch, ThemeMode, UiStyle, ViewMode } from '../types';

  let {
    settings,
    appInfo,
    onUpdate,
    onAddNetwork,
    onRemoveNetwork,
    resolvedAccent
  }: {
    settings: Settings;
    appInfo: AppInfo | null;
    onUpdate: (patch: SettingsPatch) => void;
    onAddNetwork: () => void;
    onRemoveNetwork: (id: string) => void;
    resolvedAccent: string;
  } = $props();

  const accentPresets: { name: string; value: string }[] = [
    { name: 'Azul', value: '#0078D7' },
    { name: 'Turquesa', value: '#038387' },
    { name: 'Verde', value: '#107C10' },
    { name: 'Morado', value: '#8764B8' },
    { name: 'Rosa', value: '#C239B3' },
    { name: 'Naranja', value: '#CA5010' },
    { name: 'Rojo', value: '#D13438' },
    { name: 'Gris', value: '#69797E' }
  ];

  const themes: { value: ThemeMode; label: string }[] = [
    { value: 'system', label: 'Sistema' },
    { value: 'dark', label: 'Oscuro' },
    { value: 'light', label: 'Claro' }
  ];

  const views: { value: ViewMode; label: string }[] = [
    { value: 'icons-xl', label: 'Iconos muy grandes' },
    { value: 'icons-lg', label: 'Iconos grandes' },
    { value: 'icons-md', label: 'Iconos medianos' },
    { value: 'icons-sm', label: 'Iconos pequeños' },
    { value: 'list', label: 'Lista' },
    { value: 'details', label: 'Detalles' },
    { value: 'tiles', label: 'Iconos' },
    { value: 'content', label: 'Contenido' }
  ];

  const uiStyles: { value: UiStyle; label: string }[] = [
    { value: 'w10m', label: 'Windows 10 Mobile' },
    { value: 'fluent', label: 'Windows 11' }
  ];
</script>

<div class="settings-view">
  <section class="settings-section">
    <h3>Apariencia</h3>
    <div class="setting-row">
      <span class="setting-label">
        Estilo visual
        <small>Windows 10 Mobile (Metro) o Windows 11: misma interfaz Metro con reveal, acrylic y sombras.</small>
      </span>
      <div class="segmented" role="radiogroup" aria-label="Estilo visual">
        {#each uiStyles as st}
          <button
            role="radio"
            aria-checked={settings.uiStyle === st.value}
            class:selected={settings.uiStyle === st.value}
            onclick={() => onUpdate({ uiStyle: st.value })}
          >{st.label}</button>
        {/each}
      </div>
    </div>
    <div class="setting-row">
      <span class="setting-label">
        Color de acento
        <small>Usa el color de acento configurado en Windows o elige uno de la paleta (Android pendiente).</small>
      </span>
      <div class="accent-picker">
        <button
          class="accent-system"
          class:selected={settings.accentColor === 'system'}
          onclick={() => onUpdate({ accentColor: 'system' })}
          title="Usar el color de acento del sistema de Windows"
        >
          Sistema (Windows)
        </button>
        <div class="accent-swatches">
          {#each accentPresets as p}
            <button
              class="accent-swatch"
              class:selected={settings.accentColor.toUpperCase() === p.value}
              style={`background:${p.value}`}
              onclick={() => onUpdate({ accentColor: p.value })}
              title={p.name}
              aria-label={`Acento ${p.name}`}
            ></button>
          {/each}
          <label class="accent-custom" title="Color personalizado">
            <input
              type="color"
              value={resolvedAccent}
              onchange={(e) => onUpdate({ accentColor: e.currentTarget.value.toUpperCase() })}
              aria-label="Color de acento personalizado"
            />
          </label>
        </div>
      </div>
    </div>
    <div class="setting-row">
      <span class="setting-label">Tema</span>
      <div class="segmented" role="radiogroup" aria-label="Tema">
        {#each themes as t}
          <button
            role="radio"
            aria-checked={settings.theme === t.value}
            class:selected={settings.theme === t.value}
            onclick={() => onUpdate({ theme: t.value })}
          >{t.label}</button>
        {/each}
      </div>
    </div>
    <div class="setting-row">
      <span class="setting-label">Mostrar extensiones</span>
      <button
        class="switch"
        role="switch"
        aria-checked={settings.showExtensions}
        aria-label="Mostrar extensiones"
        onclick={() => onUpdate({ showExtensions: !settings.showExtensions })}
      ><span class="switch-knob"></span></button>
    </div>
    <div class="setting-row">
      <span class="setting-label">Mostrar archivos ocultos<small>Al activarlo se recarga la carpeta actual.</small></span>
      <button
        class="switch"
        role="switch"
        aria-checked={settings.showHidden}
        aria-label="Mostrar archivos ocultos"
        onclick={() => onUpdate({ showHidden: !settings.showHidden })}
      ><span class="switch-knob"></span></button>
    </div>
  </section>

  <section class="settings-section">
    <h3>Vista</h3>
    <div class="setting-row">
      <span class="setting-label">Vista predeterminada<small>Se aplica al abrir la app. El botón Vista cambia solo la carpeta actual.</small></span>
      <select
        class="select-input"
        aria-label="Vista predeterminada"
        value={settings.defaultView}
        onchange={(e) => onUpdate({ defaultView: e.currentTarget.value as ViewMode })}
      >
        {#each views as v}
          <option value={v.value}>{v.label}</option>
        {/each}
      </select>
    </div>
  </section>

  <section class="settings-section">
    <h3>Ubicaciones de red</h3>
    {#if settings.networkLocations.length === 0}
      <p class="muted privacy-note">No hay ubicaciones de red agregadas.</p>
    {/if}
    {#each settings.networkLocations as loc (loc.id)}
      <div class="setting-row">
        <span class="setting-label">
          {loc.name}
          <small class="break">{loc.path}</small>
        </span>
        <button class="btn small danger" onclick={() => onRemoveNetwork(loc.id)}>Quitar</button>
      </div>
    {/each}
    <div class="setting-row">
      <span class="setting-label">
        Agregar ubicación de red
        <small>Por ejemplo, \\servidor\recurso o una ruta de red montada.</small>
      </span>
      <button class="btn primary" onclick={onAddNetwork}><Icon name="plus" size={16} /> Agregar</button>
    </div>
  </section>

  <section class="settings-section">
    <h3>Información</h3>
    <div class="setting-row">
      <span class="setting-label">Versión</span>
      <span class="muted">{appInfo?.version ?? '0.1.0'} ({appInfo?.platform ?? 'windows'})</span>
    </div>
    <p class="privacy-note">
      <Icon name="shield" size={18} /> wmexplorer funciona sin conexión, no envía datos ni telemetría y solo guarda
      ajustes, caché de miniaturas y registros locales en este dispositivo.
    </p>
  </section>
</div>
