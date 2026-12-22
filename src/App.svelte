<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { open as openFileDialog } from '@tauri-apps/plugin-dialog';
  import * as api from './lib/ipc';
  import { normalizeError } from './lib/ipc';
  import {
    baseName,
    categoryIcon,
    fileCategory,
    formatDate,
    formatSize,
    isHighRiskFile,
    sortEntries,
    splitStemExt,
    typeLabel
  } from './lib/format';
  import Sidebar from './lib/components/Sidebar.svelte';
  import HomeView from './lib/components/HomeView.svelte';
  import FileArea from './lib/components/FileArea.svelte';
  import CommandBar from './lib/components/CommandBar.svelte';
  import Menu from './lib/components/Menu.svelte';
  import SettingsView from './lib/components/SettingsView.svelte';
  import Icon from './lib/components/Icon.svelte';
  import CustomIcon from './lib/components/CustomIcon.svelte';
  import folderIcon from './assets/folder.png';
  import {
    DEFAULT_SETTINGS,
    type AppError,
    type AppInfo,
    type ConflictDecision,
    type ArchiveListing,
    type Entry,
    type FolderProperties,
    type JobEvent,
    type JobSummary,
    type KnownLocation,
    type ListEvent,
    type MenuItem,
    type NetworkLocation,
    type OpErrorItem,
    type PathSegment,
    type PathSuggestion,
    type SearchEvent,
    type Settings,
    type SettingsPatch,
    type SortDirection,
    type SortKey,
    type EntryProperties,
    type ViewMode,
    type VolumeInfo
  } from './lib/types';

  type NavLocation =
    | { kind: 'home'; path: null }
    | { kind: 'folder'; path: string }
    | { kind: 'settings'; path: null }
    | { kind: 'archive'; path: string; innerPath: string };

  type ModalState =
    | { type: 'newFolder'; parentPath: string; value: string; error: string | null; busy: boolean }
    | { type: 'rename'; path: string; originalName: string; value: string; error: string | null; busy: boolean }
    | { type: 'delete'; paths: string[]; names: string[]; permanent: boolean; busy: boolean; error: string | null }
    | {
        type: 'properties';
        entry: Entry;
        loading: boolean;
        props: EntryProperties | null;
        folderProps: FolderProperties | null;
        folderLoading: boolean;
        error: string | null;
      }
    | { type: 'summary'; summary: JobSummary }
    | { type: 'riskyOpen'; entry: Entry; archivePath: string | null; busy: boolean; error: string | null }
    | { type: 'errors'; title: string; message: string; detail?: string; errors: OpErrorItem[] }
    | { type: 'addNetwork'; path: string; name: string; error: string | null; busy: boolean }
    | {
        type: 'moveConfirm';
        paths: string[];
        names: string[];
        destPath: string;
        busy: boolean;
        error: string | null;
      }
    | {
        type: 'iconPicker';
        target: string;
        title: string;
        icon: string | null;
        error: string | null;
        busy: boolean;
      };

  interface ConflictState {
    jobId: number;
    conflictId: number;
    sourcePath: string;
    targetPath: string;
    isDir: boolean;
    applyToAll: boolean;
  }

  interface ActiveJob {
    id: number;
    operation: string;
    phase: 'scanning' | 'running' | 'conflict';
    totalItems: number;
    doneItems: number;
    totalBytes: number;
    doneBytes: number;
    currentPath: string | null;
    cancelling: boolean;
  }

  interface ToastState {
    message: string;
    kind: 'info' | 'success' | 'error';
  }

  interface TabItem {
    id: number;
    kind: 'home' | 'folder' | 'settings' | 'archive';
    path: string | null;
    innerPath: string;
    title: string;
    history: NavLocation[];
    historyPaths: string[];
  }

  const BUILTIN_ICONS = [
    'drive',
    'network',
    'home',
    'folder',
    'monitor',
    'image',
    'video',
    'music',
    'doc',
    'archive',
    'code',
    'file',
    'shield',
    'settings',
    'star',
    'cloud',
    'server',
    'database',
    'briefcase',
    'gamepad',
    'heart',
    'lock',
    'book',
    'film'
  ];

  const VIEW_OPTIONS: { mode: ViewMode; label: string; icon: string }[] = [
    { mode: 'icons-xl', label: 'Iconos muy grandes', icon: 'monitor' },
    { mode: 'icons-lg', label: 'Iconos grandes', icon: 'monitor' },
    { mode: 'icons-md', label: 'Iconos medianos', icon: 'monitor' },
    { mode: 'icons-sm', label: 'Iconos pequeños', icon: 'grid' },
    { mode: 'list', label: 'Lista', icon: 'list' },
    { mode: 'details', label: 'Detalles', icon: 'list' },
    { mode: 'tiles', label: 'Iconos', icon: 'grid' },
    { mode: 'content', label: 'Contenido', icon: 'list' }
  ];

  let settings = $state<Settings>({ ...DEFAULT_SETTINGS });
  let appInfo = $state<AppInfo | null>(null);
  let knownLocations = $state<KnownLocation[]>([]);
  let volumes = $state<VolumeInfo[]>([]);
  let systemDark = $state(false);
  let systemAccent = $state('#0078D7');
  let appReady = $state(false);

  let location = $state<NavLocation>({ kind: 'home', path: null });
  let history = $state<NavLocation[]>([]);
  let historyPaths = $state<string[]>([]);
  let segments = $state<PathSegment[]>([]);

  let entries = $state<Entry[]>([]);
  let loading = $state(false);
  let error = $state<AppError | null>(null);
  let currentListingId: number | null = null;
  let listingGeneration = 0;
  let resetNonce = $state(0);
  let pendingSelectPath = $state<string | null>(null);

  let viewMode = $state<ViewMode>('list');
  let sortKey = $state<SortKey>('name');
  let sortDirection = $state<SortDirection>('asc');
  let showDetailsPane = $state(false);
  let showPreviewPane = $state(false);

  let tabs = $state<TabItem[]>([
    {
      id: 1,
      kind: 'home',
      path: null,
      innerPath: '',
      title: 'Este equipo',
      history: [],
      historyPaths: []
    }
  ]);
  let activeTabId = $state(1);
  let nextTabId = 2;

  let selection = $state<Set<string>>(new Set());
  let selectionMode = $state(false);
  let anchorPath = $state<string | null>(null);
  let activeIndex = $state(-1);

  let clipboard = $state<{ mode: 'copy' | 'cut'; paths: string[] } | null>(null);

  let editingPath = $state(false);
  let pathDraft = $state('');
  let pathError = $state<string | null>(null);
  let pathSuggestions = $state<PathSuggestion[]>([]);
  let suggestionIndex = $state(-1);
  let pathInputEl: HTMLInputElement | undefined = $state();
  let pathSuggestDebounce: ReturnType<typeof setTimeout> | null = null;

  let searchActive = $state(false);
  let searchRoot = $state<string | null>(null);
  let searchQuery = $state('');
  let searchResults = $state<Entry[]>([]);
  let searchLoading = $state(false);
  let searchDone = $state(false);
  let searchTruncated = $state(false);
  let searchSkipped = $state(0);
  let searchError = $state<AppError | null>(null);
  let searchTotal = $state(0);
  let searchInputEl: HTMLInputElement | undefined = $state();
  let searchDebounce: ReturnType<typeof setTimeout> | null = null;
  let currentSearchId: number | null = null;
  let searchGeneration = 0;
  let typeAheadBuffer = '';
  let typeAheadTimer: ReturnType<typeof setTimeout> | null = null;

  let drawerOpen = $state(false);
  let menu = $state<{ x: number; y: number; title: string; items: MenuItem[] } | null>(null);
  let modal = $state<ModalState | null>(null);
  let conflict = $state<ConflictState | null>(null);
  let job = $state<ActiveJob | null>(null);
  let activeJobClipboardMode: 'copy' | 'cut' | null = null;
  let toast = $state<ToastState | null>(null);
  let toastTimer: ReturnType<typeof setTimeout> | null = null;

  let thumbMap = $state<Record<string, string>>({});
  const thumbOrder: string[] = [];
  const thumbPending = new Map<string, Promise<void>>();
  let customIconData = $state<Record<string, string>>({});
  const iconPending = new Set<string>();
  const openingPaths = new Set<string>();
  let volumesTimer: ReturnType<typeof setInterval> | null = null;
  let accentTimer: ReturnType<typeof setInterval> | null = null;
  let isMaximized = $state(false);

  function normalizeAccentHex(value: string): string {
    const match = /^#?([0-9a-fA-F]{6})$/.exec(value.trim());
    return match ? `#${match[1].toUpperCase()}` : '#0078D7';
  }

  function hexToRgb(hex: string): [number, number, number] {
    const n = parseInt(normalizeAccentHex(hex).slice(1), 16);
    return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  }

  function mixHex(hex: string, target: [number, number, number], amount: number): string {
    const [r, g, b] = hexToRgb(hex);
    const mix = (a: number, t: number) => Math.round(a + (t - a) * amount);
    return `#${[mix(r, target[0]), mix(g, target[1]), mix(b, target[2])]
      .map((v) => v.toString(16).padStart(2, '0'))
      .join('')
      .toUpperCase()}`;
  }

  const resolvedAccent = $derived(
    normalizeAccentHex(settings.accentColor === 'system' ? systemAccent : settings.accentColor)
  );

  async function refreshSystemAccent() {
    try {
      const value = await api.getSystemAccent();
      if (typeof value === 'string') systemAccent = normalizeAccentHex(value);
    } catch {
      // Mantener el último color conocido.
    }
  }

  function handleRevealPointerMove(e: PointerEvent) {
    if (document.documentElement.dataset.style !== 'fluent') return;
    if (!(e.target instanceof Element)) return;
    const target = e.target.closest<HTMLElement>(
      '.cmd, .nav-item, .icon-btn, .win-btn, .btn, .menu-item, .overflow-item, .tab, .tab-new, .tab-close, .file-row, .grid-item, .file-tile, .file-content-card, .details-row, .known-card, .known-card-main, .volume-main-button, .crumb, .sort-button, .icon-choice, .segmented button, .suggestion'
    );
    if (!target) return;
    const rect = target.getBoundingClientRect();
    target.style.setProperty('--reveal-x', `${e.clientX - rect.left}px`);
    target.style.setProperty('--reveal-y', `${e.clientY - rect.top}px`);
  }

  const isHome = $derived(location.kind === 'home');
  const isSettings = $derived(location.kind === 'settings');
  // El panel de detalles deslizable solo aplica en escritorio; en Android el toque abre directo.
  const isDesktopPlatform = $derived(
    appInfo?.platform !== 'android' && appInfo?.platform !== 'ios'
  );
  const currentFolderPath = $derived(location.kind === 'folder' ? location.path : null);
  const displayedEntries = $derived(
    sortEntries(searchActive ? searchResults : entries, sortKey, sortDirection)
  );
  const selectedEntries = $derived(displayedEntries.filter((e) => selection.has(e.path)));
  const selectedEntry = $derived(selectedEntries.length === 1 ? selectedEntries[0] : null);
  let paneProps = $state<EntryProperties | null>(null);
  let paneFolderProps = $state<FolderProperties | null>(null);
  let paneLoading = $state(false);
  let paneReqSeq = 0;
  const cutPaths = $derived(new Set(clipboard?.mode === 'cut' ? clipboard.paths : []));
  const canGoUp = $derived(
    (location.kind === 'folder' && segments.length > 1) || location.kind === 'archive'
  );
  const contentResetToken = $derived(
    searchActive
      ? `search:${searchRoot}:${searchQuery}:${searchGeneration}`
      : location.kind === 'archive'
        ? `archive:${location.path}:${location.innerPath}:${resetNonce}`
        : `folder:${location.path ?? 'home'}:${resetNonce}`
  );
  const listError = $derived(searchActive ? searchError : error);
  const listLoading = $derived(searchActive ? false : loading && entries.length === 0);
  const showContentFileArea = $derived(location.kind === 'folder' || location.kind === 'archive');
  const canGoBack = $derived(location.kind !== 'home' || history.length > 0);

  const sortLabels: Record<SortKey, string> = {
    name: 'Nombre',
    dateModified: 'Fecha de modificación',
    size: 'Tamaño',
    type: 'Tipo'
  };

  function volumeDriveLetter(vol: VolumeInfo): string {
    const match = /^([A-Za-z]:)/.exec(vol.mountPath) ?? /^([A-Za-z]:)/.exec(vol.id);
    return match ? match[1].toUpperCase() : '';
  }

  function volumeTargetKey(vol: VolumeInfo): string {
    const letter = volumeDriveLetter(vol);
    return letter ? `drive:${letter}` : `drive:${vol.id}`;
  }

  function networkTargetKey(loc: NetworkLocation): string {
    return `network:${loc.id}`;
  }

  function folderTargetKey(path: string): string {
    return `folder:${path.replace(/[\\/]+$/, '').toLowerCase()}`;
  }

  const ARCHIVE_PREVIEW_EXTS = ['zip', 'rar', '7z', 'iso', 'img'];

  function isArchivePreviewEntry(entry: Entry): boolean {
    return (
      entry.kind === 'file' &&
      !!entry.extension &&
      ARCHIVE_PREVIEW_EXTS.includes(entry.extension.toLowerCase())
    );
  }

  function parentDirectory(path: string): string {
    const trimmed = path.replace(/[\\/]+$/, '');
    const idx = Math.max(trimmed.lastIndexOf('\\'), trimmed.lastIndexOf('/'));
    if (idx < 0) return path;
    if (idx === 2 && /^[A-Za-z]:/.test(trimmed)) return trimmed.slice(0, 3);
    return trimmed.slice(0, idx);
  }

  function parentInnerPath(innerPath: string): string {
    const idx = innerPath.lastIndexOf('/');
    return idx >= 0 ? innerPath.slice(0, idx) : '';
  }

  function archiveSegments(archivePath: string, innerPath: string) {
    const segmentsOut: PathSegment[] = [{ name: baseName(archivePath) || archivePath, path: '' }];
    let acc = '';
    for (const part of innerPath.split('/').filter(Boolean)) {
      acc = acc ? `${acc}/${part}` : part;
      segmentsOut.push({ name: part, path: acc });
    }
    return segmentsOut;
  }

  function archiveExtension(name: string): string | null {
    const idx = name.lastIndexOf('.');
    if (idx <= 0 || idx >= name.length - 1) return null;
    return name.slice(idx + 1).toLowerCase();
  }

  function buildArchiveEntries(listing: ArchiveListing, prefix: string): Entry[] {
    const prefixNorm = prefix.replace(/^\/+|\/+$/g, '');
    const prefixLower = prefixNorm.toLowerCase();
    const map = new Map<string, Entry>();
    for (const item of listing.entries) {
      const full = item.path.replace(/^\/+|\/+$/g, '');
      if (!full) continue;
      let rest: string;
      if (prefixNorm) {
        if (!full.toLowerCase().startsWith(prefixLower + '/')) continue;
        rest = full.slice(prefixNorm.length + 1);
      } else {
        rest = full;
      }
      if (!rest) continue;
      if (rest.includes('/')) {
        const first = rest.split('/')[0];
        const dirRel = prefixNorm ? `${prefixNorm}/${first}` : first;
        if (!map.has(dirRel)) {
          map.set(dirRel, {
            path: dirRel,
            name: first,
            kind: 'folder',
            sizeBytes: 0,
            modifiedMs: null,
            createdMs: null,
            extension: null,
            isHidden: false,
            isReadOnly: true,
            canOpen: true
          });
        }
        continue;
      }
      const rel = prefixNorm ? `${prefixNorm}/${rest}` : rest;
      if (item.isDir) {
        if (!map.has(rel)) {
          map.set(rel, {
            path: rel,
            name: rest,
            kind: 'folder',
            sizeBytes: 0,
            modifiedMs: item.modifiedMs,
            createdMs: null,
            extension: null,
            isHidden: false,
            isReadOnly: true,
            canOpen: true
          });
        }
      } else {
        map.set(rel, {
          path: rel,
          name: rest,
          kind: 'file',
          sizeBytes: item.sizeBytes,
          modifiedMs: item.modifiedMs,
          createdMs: null,
          extension: archiveExtension(rest),
          isHidden: false,
          isReadOnly: true,
          canOpen: true
        });
      }
    }
    return [...map.values()];
  }

  const archiveCache = new Map<string, ArchiveListing>();
  let archiveLoadSeq = 0;
  let archiveMeta = $state<ArchiveListing | null>(null);

  const activeArchiveListing = $derived(
    location.kind === 'archive' ? archiveMeta : null
  );

  async function loadArchive(archivePath: string, innerPath: string, force = false) {
    const seq = ++archiveLoadSeq;
    loading = true;
    error = null;
    entries = [];
    archiveMeta = null;
    segments = archiveSegments(archivePath, innerPath);
    activeIndex = -1;
    let listing = force ? undefined : archiveCache.get(archivePath);
    if (!listing) {
      try {
        const fetched = await api.listArchive(archivePath);
        archiveCache.set(archivePath, fetched);
        listing = fetched;
      } catch (e) {
        if (seq === archiveLoadSeq) {
          loading = false;
          error = normalizeError(e);
          entries = [];
        }
        return;
      }
    }
    if (seq !== archiveLoadSeq) return;
    if (location.kind !== 'archive' || location.path !== archivePath || location.innerPath !== innerPath) {
      return;
    }
    archiveMeta = listing;
    entries = buildArchiveEntries(listing, innerPath);
    loading = false;
    error = null;
  }

  function showArchive(archivePath: string, innerPath = '', push = true) {
    if (location.kind === 'archive' && location.path === archivePath && location.innerPath === innerPath) {
      refreshCurrent();
      return;
    }
    if (push) pushHistory();
    exitSearchInternal(false);
    stopListing();
    closeMenus();
    clearSelectionState();
    editingPath = false;
    pathError = null;
    pendingSelectPath = null;
    location = { kind: 'archive', path: archivePath, innerPath };
    loadArchive(archivePath, innerPath);
  }

  function openCurrentArchiveExternally() {
    if (location.kind === 'archive') openExternalFile(location.path);
  }

  function navigateArchiveInner(innerPath: string) {
    if (location.kind !== 'archive') return;
    showArchive(location.path, innerPath, true);
  }

  async function openExternalFile(path: string) {
    try {
      await api.openEntry(path);
    } catch (e) {
      showToast(normalizeError(e).message, 'error');
    }
  }

  async function openArchiveInnerItem(entry: Entry) {
    if (location.kind !== 'archive' || entry.kind === 'folder') return;
    const archivePath = location.path;
    try {
      showToast('Extrayendo elemento a carpeta temporal…', 'info');
      const extracted = await api.extractArchiveEntry(archivePath, entry.path);
      await api.openEntry(extracted);
    } catch (e) {
      showToast(normalizeError(e).message, 'error');
    }
  }

  function folderCustomIconView(path: string): { kind: 'builtin' | 'img'; value: string } | null {
    const spec = customIconSpec(folderTargetKey(path));
    return spec ? viewForIconSpec(spec, 'folder') : null;
  }

  function customIconSpec(target: string): string | null {
    const list = settings.customIcons ?? [];
    return list.find((c) => c.target === target)?.icon ?? null;
  }

  function loadIconSpec(spec: string) {
    if (!spec.startsWith('file:')) return;
    if (customIconData[spec] || iconPending.has(spec)) return;
    iconPending.add(spec);
    const path = spec.slice(5);
    api
      .getIconDataUrl(path)
      .then((url) => {
        customIconData = { ...customIconData, [spec]: url };
      })
      .catch(() => {})
      .finally(() => iconPending.delete(spec));
  }

  function viewForIconSpec(spec: string | null, fallback: string): { kind: 'builtin' | 'img'; value: string } {
    if (!spec) return { kind: 'builtin', value: fallback };
    if (spec.startsWith('builtin:')) return { kind: 'builtin', value: spec.slice(8) };
    if (spec.startsWith('file:')) {
      const src = customIconData[spec];
      if (src) return { kind: 'img', value: src };
    }
    return { kind: 'builtin', value: fallback };
  }

  function iconForVolume(vol: VolumeInfo) {
    return viewForIconSpec(customIconSpec(volumeTargetKey(vol)), 'drive');
  }

  function iconForNetwork(loc: NetworkLocation) {
    return viewForIconSpec(customIconSpec(networkTargetKey(loc)), 'network');
  }

  function requestEditIcon(target: string, title: string) {
    clearMenusOnly();
    const existing = customIconSpec(target);
    modal = { type: 'iconPicker', target, title, icon: existing, error: null, busy: false };
    if (existing?.startsWith('file:')) loadIconSpec(existing);
  }

  function onEditVolumeIcon(vol: VolumeInfo) {
    requestEditIcon(volumeTargetKey(vol), `Icono de ${vol.label}${volumeDriveLetter(vol) ? ` (${volumeDriveLetter(vol)})` : ''}`);
  }

  function onEditNetworkIcon(loc: NetworkLocation) {
    requestEditIcon(networkTargetKey(loc), `Icono de ${loc.name}`);
  }

  function chooseBuiltinIcon(name: string) {
    if (modal && modal.type === 'iconPicker') {
      modal.icon = `builtin:${name}`;
      modal.error = null;
    }
  }

  async function chooseIcoFile() {
    if (!modal || modal.type !== 'iconPicker' || modal.busy) return;
    try {
      const selected = await openFileDialog({
        multiple: false,
        directory: false,
        title: 'Elegir icono (.ico)',
        filters: [{ name: 'Iconos de Windows', extensions: ['ico'] }]
      });
      if (!selected || Array.isArray(selected)) return;
      const spec = `file:${selected}`;
      const url = await api.getIconDataUrl(selected);
      customIconData = { ...customIconData, [spec]: url };
      if (modal && modal.type === 'iconPicker') {
        modal.icon = spec;
        modal.error = null;
      }
    } catch (e) {
      if (modal && modal.type === 'iconPicker') {
        modal.error = normalizeError(e).message;
      }
    }
  }

  async function saveIconPicker(remove: boolean) {
    if (!modal || modal.type !== 'iconPicker' || modal.busy) return;
    const current = modal;
    current.busy = true;
    current.error = null;
    const chosen = remove ? null : current.icon;
    const nextList = (settings.customIcons ?? []).filter((c) => c.target !== current.target);
    if (chosen) nextList.push({ target: current.target, icon: chosen });
    try {
      settings = await api.updateSettings({ customIcons: nextList });
      modal = null;
      showToast(chosen ? 'Icono actualizado' : 'Icono restablecido', 'success');
    } catch (e) {
      if (modal && modal.type === 'iconPicker') {
        modal.busy = false;
        modal.error = normalizeError(e).message;
      }
    }
  }

  function normalizeViewMode(value: string): ViewMode {
    if (value === 'grid') return 'icons-md';
    const allowed: ViewMode[] = [
      'icons-xl',
      'icons-lg',
      'icons-md',
      'icons-sm',
      'list',
      'details',
      'tiles',
      'content'
    ];
    return (allowed as string[]).includes(value) ? (value as ViewMode) : 'list';
  }

  function currentTabTitle(): string {
    if (location.kind === 'home') return 'Este equipo';
    if (location.kind === 'settings') return 'Configuración';
    if (location.kind === 'archive') {
      if (location.innerPath) {
        const parts = location.innerPath.split('/');
        return parts[parts.length - 1] || baseName(location.path);
      }
      return baseName(location.path) || location.path;
    }
    return baseName(location.path) || location.path;
  }

  function saveActiveTabState() {
    const idx = tabs.findIndex((t) => t.id === activeTabId);
    if (idx >= 0) {
      tabs[idx] = {
        ...tabs[idx],
        kind: location.kind,
        path: location.path,
        innerPath: location.kind === 'archive' ? location.innerPath : '',
        title: currentTabTitle(),
        history: [...history],
        historyPaths: [...historyPaths]
      };
    }
  }

  function resetTransientForTab() {
    stopListing();
    stopSearchInternal();
    archiveLoadSeq++;
    editingPath = false;
    pathError = null;
    pathSuggestions = [];
    searchActive = false;
    searchRoot = null;
    searchQuery = '';
    searchResults = [];
    searchLoading = false;
    searchDone = false;
    searchTruncated = false;
    searchSkipped = 0;
    searchError = null;
    searchTotal = 0;
    clearSelectionState();
    closeMenus();
    pendingSelectPath = null;
    activeIndex = -1;
    paneProps = null;
    paneFolderProps = null;
    paneLoading = false;
    paneReqSeq++;
  }

  function loadTabIntoView(tab: TabItem) {
    resetTransientForTab();
    history = [...tab.history];
    historyPaths = [...tab.historyPaths];
    if (tab.kind === 'folder' && tab.path) {
      location = { kind: 'folder', path: tab.path };
      entries = [];
      segments = [];
      loading = false;
      error = null;
      loadFolder(tab.path);
    } else if (tab.kind === 'archive' && tab.path) {
      const inner = tab.innerPath || '';
      location = { kind: 'archive', path: tab.path, innerPath: inner };
      entries = [];
      segments = archiveSegments(tab.path, inner);
      loadArchive(tab.path, inner);
    } else if (tab.kind === 'settings') {
      location = { kind: 'settings', path: null };
      stopListing();
      entries = [];
      segments = [];
      loading = false;
      error = null;
    } else {
      location = { kind: 'home', path: null };
      stopListing();
      entries = [];
      segments = [];
      loading = false;
      error = null;
      refreshHome();
    }
  }

  function switchTab(id: number) {
    if (id === activeTabId) return;
    const target = tabs.find((t) => t.id === id);
    if (!target) return;
    saveActiveTabState();
    activeTabId = id;
    loadTabIntoView(target);
  }

  function newTab() {
    saveActiveTabState();
    const id = nextTabId++;
    const tab: TabItem = {
      id,
      kind: 'home',
      path: null,
      innerPath: '',
      title: 'Este equipo',
      history: [],
      historyPaths: []
    };
    tabs = [...tabs, tab];
    activeTabId = id;
    loadTabIntoView(tab);
  }

  function closeTab(id: number) {
    if (tabs.length <= 1) {
      showHome(false);
      return;
    }
    const idx = tabs.findIndex((t) => t.id === id);
    if (idx < 0) return;
    const wasActive = id === activeTabId;
    const targetId = wasActive ? (tabs[idx - 1]?.id ?? tabs[idx + 1]?.id ?? activeTabId) : activeTabId;
    tabs = tabs.filter((t) => t.id !== id);
    if (wasActive) {
      const target = tabs.find((t) => t.id === targetId);
      if (target) {
        activeTabId = target.id;
        loadTabIntoView(target);
      }
    }
  }

  function cycleTab(direction: number) {
    if (tabs.length <= 1) return;
    const idx = tabs.findIndex((t) => t.id === activeTabId);
    if (idx < 0) return;
    const next = (idx + direction + tabs.length) % tabs.length;
    switchTab(tabs[next].id);
  }

  function autofocus(node: HTMLInputElement) {
    tick().then(() => {
      node.focus();
      node.select();
    });
  }

  function selectStem(node: HTMLInputElement, originalName: string) {
    tick().then(() => {
      node.focus();
      const [stem] = splitStemExt(originalName);
      if (node.value === originalName) {
        node.setSelectionRange(0, stem.length);
      } else {
        node.select();
      }
    });
  }

  function showToast(message: string, kind: 'info' | 'success' | 'error' = 'info') {
    toast = { message, kind };
    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      toast = null;
      toastTimer = null;
    }, 3800);
  }

  function closeMenus() {
    menu = null;
  }

  function clearSelectionState() {
    resetTypeAhead();
    selection = new Set();
    selectionMode = false;
    anchorPath = null;
  }

  function rememberPath(path: string) {
    historyPaths = [path, ...historyPaths.filter((p) => p.toLowerCase() !== path.toLowerCase())].slice(0, 30);
  }

  function pushHistory() {
    if (location.kind === 'settings') return;
    history = [...history, location].slice(-60);
  }

  // ---------------- Navegación y listado ----------------

  function stopListing() {
    listingGeneration++;
    if (currentListingId !== null) {
      const id = currentListingId;
      currentListingId = null;
      api.cancelOperation(id).catch(() => {});
    }
    currentListingId = null;
  }

  async function loadFolder(path: string) {
    stopListing();
    const gen = listingGeneration;
    loading = true;
    error = null;
    entries = [];
    segments = [];
    activeIndex = -1;
    resetNonce++;
    try {
      const id = await api.startListing(path, settings.showHidden, (ev) => {
        if (gen !== listingGeneration) return;
        handleListingEvent(ev);
      });
      if (gen !== listingGeneration) {
        api.cancelOperation(id).catch(() => {});
        return;
      }
      currentListingId = id;
    } catch (e) {
      if (gen === listingGeneration) {
        loading = false;
        error = normalizeError(e);
      }
    }
  }

  function handleListingEvent(ev: ListEvent) {
    switch (ev.type) {
      case 'started':
        segments = ev.segments;
        break;
      case 'batch':
        entries = entries.concat(ev.entries);
        loading = false;
        tryApplyPendingSelect();
        break;
      case 'done':
        loading = false;
        tryApplyPendingSelect();
        break;
      case 'error':
        loading = false;
        error = ev.error;
        break;
      case 'cancelled':
        loading = false;
        break;
    }
  }

  function tryApplyPendingSelect() {
    if (!pendingSelectPath) return;
    const needle = pendingSelectPath.toLowerCase();
    const found = displayedEntries.find((e) => e.path.toLowerCase() === needle);
    if (found) {
      selection = new Set([found.path]);
      anchorPath = found.path;
      activeIndex = displayedEntries.findIndex((e) => e.path === found.path);
      pendingSelectPath = null;
    }
  }

  function refreshFolder() {
    if (location.kind === 'folder') {
      loadFolder(location.path);
    }
  }

  async function refreshHome() {
    try {
      const [locs, vols] = await Promise.all([api.getKnownLocations(), api.listVolumes()]);
      knownLocations = locs;
      volumes = vols;
    } catch {
      // Mantener los datos previos si falla un refresco.
    }
  }

  function refreshCurrent() {
    if (location.kind === 'folder') {
      if (searchActive) rerunSearch();
      else loadFolder(location.path);
    } else if (location.kind === 'archive') {
      archiveCache.delete(location.path);
      loadArchive(location.path, location.innerPath, true);
    } else if (location.kind === 'home') {
      refreshHome();
    }
  }

  function showHome(push: boolean) {
    if (push) pushHistory();
    exitSearchInternal(false);
    closeMenus();
    clearSelectionState();
    archiveLoadSeq++;
    archiveMeta = null;
    stopListing();
    location = { kind: 'home', path: null };
    entries = [];
    segments = [];
    loading = false;
    error = null;
    refreshHome();
  }

  function showFolder(path: string, push: boolean) {
    if (location.kind === 'folder' && location.path.toLowerCase() === path.toLowerCase()) {
      if (searchActive) {
        exitSearch();
        return;
      }
      refreshFolder();
      return;
    }
    if (push) pushHistory();
    exitSearchInternal(false);
    archiveLoadSeq++;
    archiveMeta = null;
    location = { kind: 'folder', path };
    rememberPath(path);
    closeMenus();
    clearSelectionState();
    pathError = null;
    editingPath = false;
    loadFolder(path);
  }

  function navigateTo(path: string) {
    showFolder(path, true);
  }

  function goUp() {
    if (location.kind === 'archive') {
      if (location.innerPath) {
        showArchive(location.path, parentInnerPath(location.innerPath), true);
      } else {
        showFolder(parentDirectory(location.path), true);
      }
      return;
    }
    if (location.kind !== 'folder' || segments.length <= 1) return;
    showFolder(segments[segments.length - 2].path, true);
  }

  function goBack() {
    closeMenus();
    if (editingPath) {
      cancelEditPath();
      return;
    }
    if (searchActive) {
      exitSearch();
      return;
    }
    if (selectionMode) {
      exitSelectionMode();
      return;
    }
    if (drawerOpen) {
      drawerOpen = false;
      return;
    }
    if (history.length > 0) {
      const prev = history[history.length - 1];
      history = history.slice(0, -1);
      if (prev.kind === 'home') {
        exitSearchInternal(false);
        location = { kind: 'home', path: null };
        stopListing();
        entries = [];
        segments = [];
        loading = false;
        error = null;
        clearSelectionState();
        refreshHome();
      } else if (prev.kind === 'folder') {
        exitSearchInternal(false);
        location = { kind: 'folder', path: prev.path };
        rememberPath(prev.path);
        closeMenus();
        clearSelectionState();
        loadFolder(prev.path);
      } else if (prev.kind === 'archive') {
        exitSearchInternal(false);
        stopListing();
        closeMenus();
        clearSelectionState();
        location = { kind: 'archive', path: prev.path, innerPath: prev.innerPath };
        loadArchive(prev.path, prev.innerPath);
      }
      return;
    }
    if (location.kind === 'folder') {
      showHome(false);
    } else if (location.kind === 'settings') {
      showHome(false);
    } else if (location.kind === 'archive') {
      showFolder(parentDirectory(location.path), false);
    }
  }

  function openSettings() {
    pushHistory();
    exitSearchInternal(false);
    stopListing();
    location = { kind: 'settings', path: null };
    closeMenus();
    clearSelectionState();
  }

  // ---------------- Búsqueda ----------------

  function stopSearchInternal() {
    searchGeneration++;
    if (currentSearchId !== null) {
      const id = currentSearchId;
      currentSearchId = null;
      api.cancelOperation(id).catch(() => {});
    }
    if (searchDebounce) {
      clearTimeout(searchDebounce);
      searchDebounce = null;
    }
  }

  function exitSearchInternal(clearSelection: boolean) {
    stopSearchInternal();
    searchActive = false;
    searchRoot = null;
    searchQuery = '';
    searchResults = [];
    searchLoading = false;
    searchDone = false;
    searchTruncated = false;
    searchSkipped = 0;
    searchError = null;
    searchTotal = 0;
    if (clearSelection) clearSelectionState();
  }

  function exitSearch() {
    exitSearchInternal(true);
    resetNonce++;
  }

  function enterSearch() {
    if (location.kind !== 'folder') return;
    clearSelectionState();
    exitSearchInternal(false);
    searchActive = true;
    searchRoot = location.path;
    searchQuery = '';
    searchResults = [];
    searchDone = false;
    searchLoading = false;
    searchError = null;
    closeMenus();
    tick().then(() => searchInputEl?.focus());
  }

  // ---------------- Selección incremental al escribir (type-ahead) ----------------

  function normalizeTypeAheadText(value: string): string {
    return value
      .normalize('NFD')
      .replace(/[\u0300-\u036f]/g, '')
      .toLowerCase();
  }

  function resetTypeAhead() {
    typeAheadBuffer = '';
    if (typeAheadTimer) {
      clearTimeout(typeAheadTimer);
      typeAheadTimer = null;
    }
  }

  function scheduleTypeAheadReset() {
    if (typeAheadTimer) clearTimeout(typeAheadTimer);
    typeAheadTimer = setTimeout(() => {
      typeAheadBuffer = '';
      typeAheadTimer = null;
    }, 1200);
  }

  function applyTypeAhead(buffer: string) {
    const needle = normalizeTypeAheadText(buffer);
    if (!needle) return;
    const list = displayedEntries;
    const idx = list.findIndex((e) => normalizeTypeAheadText(e.name).startsWith(needle));
    if (idx >= 0) {
      selection = new Set([list[idx].path]);
      anchorPath = list[idx].path;
      activeIndex = idx;
      closeMenus();
    }
  }

  function handleTypeAhead(key: string) {
    typeAheadBuffer += key;
    scheduleTypeAheadReset();
    applyTypeAhead(typeAheadBuffer);
  }

  function onSearchInput(value: string) {
    searchQuery = value;
    const q = value.trim();
    stopSearchInternal();
    searchError = null;
    if (!q) {
      searchResults = [];
      searchLoading = false;
      searchDone = false;
      searchTruncated = false;
      searchSkipped = 0;
      searchTotal = 0;
      return;
    }
    searchLoading = true;
    searchDone = false;
    searchResults = [];
    searchTruncated = false;
    searchSkipped = 0;
    searchTotal = 0;
    searchDebounce = setTimeout(() => {
      searchDebounce = null;
      runSearch(q);
    }, 250);
  }

  async function runSearch(q: string) {
    if (!searchRoot || !q) return;
    stopSearchInternal();
    const gen = searchGeneration;
    const root = searchRoot;
    searchLoading = true;
    searchDone = false;
    searchResults = [];
    searchError = null;
    searchTruncated = false;
    searchSkipped = 0;
    try {
      const id = await api.startSearch(root, q, settings.showHidden, (ev) => {
        if (gen !== searchGeneration) return;
        handleSearchEvent(ev);
      });
      if (gen !== searchGeneration) {
        api.cancelOperation(id).catch(() => {});
        return;
      }
      currentSearchId = id;
    } catch (e) {
      if (gen === searchGeneration) {
        searchLoading = false;
        searchDone = true;
        searchError = normalizeError(e);
      }
    }
  }

  function handleSearchEvent(ev: SearchEvent) {
    switch (ev.type) {
      case 'started':
        break;
      case 'batch':
        searchResults = searchResults.concat(ev.entries);
        break;
      case 'done':
        searchLoading = false;
        searchDone = true;
        searchTotal = ev.total;
        searchTruncated = ev.truncated;
        searchSkipped = ev.skippedDirs;
        break;
      case 'error':
        searchLoading = false;
        searchDone = true;
        searchError = ev.error;
        break;
      case 'cancelled':
        searchLoading = false;
        break;
    }
  }

  function rerunSearch() {
    if (searchActive && searchQuery.trim()) {
      runSearch(searchQuery.trim());
    }
  }

  // ---------------- Selección ----------------

  function toggleSelection(path: string) {
    const next = new Set(selection);
    if (next.has(path)) next.delete(path);
    else next.add(path);
    selection = next;
  }

  function selectRangeTo(path: string) {
    if (!anchorPath) {
      selection = new Set([path]);
      return;
    }
    const list = displayedEntries;
    const from = list.findIndex((e) => e.path.toLowerCase() === anchorPath!.toLowerCase());
    const to = list.findIndex((e) => e.path.toLowerCase() === path.toLowerCase());
    if (from < 0 || to < 0) return;
    const [start, end] = from < to ? [from, to] : [to, from];
    const next = new Set(selection);
    for (let i = start; i <= end; i++) next.add(list[i].path);
    selection = next;
  }

  function enterSelectionMode() {
    if (location.kind !== 'folder') return;
    clearMenusOnly();
    selectionMode = true;
    if (activeIndex < 0 && displayedEntries.length > 0) activeIndex = 0;
  }

  function exitSelectionMode() {
    clearSelectionState();
  }

  function selectAllVisible() {
    if (location.kind === 'archive' || displayedEntries.length === 0) return;
    selection = new Set(displayedEntries.map((e) => e.path));
    selectionMode = true;
  }

  function clearMenusOnly() {
    menu = null;
  }

  function handleActivate(entry: Entry, index: number, event: MouseEvent | PointerEvent) {
    activeIndex = index;
    resetTypeAhead();
    clearMenusOnly();
    if (selectionMode) {
      toggleSelection(entry.path);
      anchorPath = entry.path;
      return;
    }
    const mouse = event as MouseEvent;
    if (!isDesktopPlatform) {
      // En Android/táctil un toque sigue abriendo directamente; sin drawer de detalles.
      if (mouse.ctrlKey || mouse.metaKey) {
        toggleSelection(entry.path);
        anchorPath = entry.path;
        return;
      }
      if (mouse.shiftKey && anchorPath) {
        selectRangeTo(entry.path);
        return;
      }
      clearSelectionState();
      openEntryItem(entry);
      return;
    }
    if (mouse.ctrlKey || mouse.metaKey) {
      toggleSelection(entry.path);
      anchorPath = entry.path;
      return;
    }
    if (mouse.shiftKey && anchorPath) {
      selectRangeTo(entry.path);
      return;
    }
    selection = new Set([entry.path]);
    anchorPath = entry.path;
  }

  function handleMarqueeSelect(paths: string[], additive: boolean) {
    closeMenus();
    if (paths.length === 0) {
      if (!additive) {
        clearSelectionState();
      }
      return;
    }
    const next = additive ? new Set(selection) : new Set<string>();
    paths.forEach((p) => next.add(p));
    selection = next;
    selectionMode = true;
    anchorPath = paths[0];
    const idx = displayedEntries.findIndex((e) => e.path === paths[0]);
    if (idx >= 0) activeIndex = idx;
  }

  // ---------------- Abrir / operaciones ----------------

  function requestRiskyOpen(entry: Entry, archivePath: string | null = null) {
    clearMenusOnly();
    modal = {
      type: 'riskyOpen',
      entry,
      archivePath,
      busy: false,
      error: null
    };
  }

  async function confirmRiskyOpen() {
    if (!modal || modal.type !== 'riskyOpen' || modal.busy) return;
    const current = modal;
    current.busy = true;
    current.error = null;
    try {
      if (current.archivePath) {
        showToast('Extrayendo elemento a carpeta temporal…', 'info');
        const extracted = await api.extractArchiveEntry(current.archivePath, current.entry.path);
        await api.openEntry(extracted);
      } else {
        await api.openEntry(current.entry.path);
      }
      modal = null;
    } catch (e) {
      if (modal && modal.type === 'riskyOpen') {
        modal.busy = false;
        modal.error = normalizeError(e).message;
      }
    }
  }

  async function openEntryItem(entry: Entry) {
    clearMenusOnly();
    if (location.kind === 'archive') {
      if (entry.kind === 'folder') {
        navigateArchiveInner(entry.path);
        return;
      }
      if (isHighRiskFile(entry.name)) {
        requestRiskyOpen(entry, location.path);
        return;
      }
      await openArchiveInnerItem(entry);
      return;
    }
    if (entry.kind === 'folder') {
      navigateTo(entry.path);
      return;
    }
    if (isArchivePreviewEntry(entry)) {
      showArchive(entry.path);
      return;
    }
    if (isHighRiskFile(entry.name)) {
      requestRiskyOpen(entry);
      return;
    }
    if (openingPaths.has(entry.path)) return;
    openingPaths.add(entry.path);
    try {
      await api.openEntry(entry.path);
    } catch (e) {
      showToast(normalizeError(e).message, 'error');
    } finally {
      openingPaths.delete(entry.path);
    }
  }

  function selectionTargets(): Entry[] {
    return displayedEntries.filter((e) => selection.has(e.path));
  }

  function copySelection(mode: 'copy' | 'cut') {
    if (location.kind === 'archive') return;
    const targets = selectionTargets();
    if (targets.length === 0) return;
    clipboard = { mode, paths: targets.map((t) => t.path) };
    exitSelectionMode();
    clearMenusOnly();
    showToast(
      mode === 'copy'
        ? `${targets.length} ${targets.length === 1 ? 'elemento copiado' : 'elementos copiados'}`
        : `${targets.length} ${targets.length === 1 ? 'elemento cortado' : 'elementos cortados'}`,
      'info'
    );
  }

  function startPaste() {
    if (!clipboard || location.kind !== 'folder' || searchActive || job) return;
    clearMenusOnly();
    if (clipboard.mode === 'cut') {
      modal = {
        type: 'moveConfirm',
        paths: [...clipboard.paths],
        names: [...clipboard.paths].map((p) => baseName(p)),
        destPath: location.path,
        busy: false,
        error: null
      };
      return;
    }
    beginPaste();
  }

  function confirmMove() {
    if (!modal || modal.type !== 'moveConfirm' || modal.busy) return;
    modal = null;
    beginPaste();
  }

  function beginPaste() {
    if (!clipboard || location.kind !== 'folder' || searchActive || job) return;
    const dest = location.path;
    const mode = clipboard.mode;
    const sources = [...clipboard.paths];
    activeJobClipboardMode = mode;
    const handler = (ev: JobEvent) => handleJobEvent(ev);
    const promise = mode === 'copy' ? api.startCopy(sources, dest, handler) : api.startMove(sources, dest, handler);
    promise.catch((e) => {
      showToast(normalizeError(e).message, 'error');
      job = null;
      activeJobClipboardMode = null;
    });
  }

  function requestAddNetwork() {
    clearMenusOnly();
    modal = { type: 'addNetwork', path: '', name: '', error: null, busy: false };
  }

  async function submitAddNetwork() {
    if (!modal || modal.type !== 'addNetwork' || modal.busy) return;
    const current = modal;
    const pathInput = current.path.trim();
    if (!pathInput) {
      current.error = 'Escribe una ruta de red, por ejemplo \\\\servidor\\recurso.';
      return;
    }
    current.busy = true;
    current.error = null;
    try {
      let resolvedPath = pathInput;
      try {
        const res = await api.resolvePathInput(pathInput);
        if (res.kind !== 'folder') {
          throw new Error('La ruta de red debe ser una carpeta.');
        }
        resolvedPath = res.path;
      } catch (inner) {
        // Permitir guardar una ruta UNC aunque el recurso esté desconectado en este momento.
        const isUnc = /^\\\\[^\\]+\\[^\\]+/.test(pathInput);
        const isAbs = /^[A-Za-z]:[\\/]/.test(pathInput);
        if (!isUnc && !isAbs) throw inner;
      }
      const name = current.name.trim() || baseName(resolvedPath) || resolvedPath;
      const loc = {
        id: `net-${Date.now()}-${Math.floor(Math.random() * 10000)}`,
        name,
        path: resolvedPath
      };
      const saved = await api.updateSettings({
        networkLocations: [...settings.networkLocations, loc]
      });
      settings = saved;
      modal = null;
      showToast('Ubicación de red agregada', 'success');
    } catch (e) {
      if (modal && modal.type === 'addNetwork') {
        modal.busy = false;
        modal.error = normalizeError(e).message;
      }
    }
  }

  async function removeNetwork(id: string) {
    const next = settings.networkLocations.filter((l) => l.id !== id);
    try {
      settings = await api.updateSettings({ networkLocations: next });
      showToast('Ubicación de red eliminada', 'info');
    } catch (e) {
      showToast(normalizeError(e).message, 'error');
    }
  }

  async function toggleHiddenForTargets() {
    if (location.kind === 'archive') return;
    const targets = selectionTargets();
    if (targets.length === 0) return;
    const makeHidden = targets.some((t) => !t.isHidden);
    clearMenusOnly();
    const results = await Promise.all(
      targets.map(async (t) => {
        try {
          await api.setEntryHidden(t.path, makeHidden);
          return { ok: true as const, path: t.path };
        } catch (e) {
          return { ok: false as const, path: t.path, error: normalizeError(e) };
        }
      })
    );
    const failures = results.filter((r) => !r.ok);
    clearSelectionState();
    if (searchActive) rerunSearch();
    else if (location.kind === 'folder') loadFolder(location.path);
    if (failures.length > 0) {
      const first = failures[0];
      showToast(
        first && !first.ok ? `No se pudo actualizar ${baseName(first.path)}: ${first.error.message}` : 'Error al ocultar.',
        'error'
      );
    } else {
      const n = targets.length;
      showToast(
        makeHidden
          ? `${n} ${n === 1 ? 'elemento ocultado' : 'elementos ocultados'}`
          : `${n} ${n === 1 ? 'elemento mostrado' : 'elementos mostrados'}`,
        'success'
      );
    }
  }

  function handleJobEvent(ev: JobEvent) {
    switch (ev.type) {
      case 'scanning':
        if (!job || job.id !== ev.jobId) {
          job = {
            id: ev.jobId,
            operation: ev.operation,
            phase: 'scanning',
            totalItems: ev.totalItems,
            doneItems: 0,
            totalBytes: ev.totalBytes,
            doneBytes: 0,
            currentPath: null,
            cancelling: false
          };
        } else {
          job.phase = 'scanning';
          job.operation = ev.operation;
        }
        break;
      case 'progress':
        if (!job || job.id !== ev.jobId) {
          job = {
            id: ev.jobId,
            operation: ev.operation,
            phase: 'running',
            totalItems: ev.totalItems,
            doneItems: ev.doneItems,
            totalBytes: ev.totalBytes,
            doneBytes: ev.doneBytes,
            currentPath: ev.currentPath,
            cancelling: false
          };
        } else {
          job.phase = 'running';
          job.operation = ev.operation;
          job.totalItems = ev.totalItems;
          job.doneItems = ev.doneItems;
          job.totalBytes = ev.totalBytes;
          job.doneBytes = ev.doneBytes;
          job.currentPath = ev.currentPath;
        }
        break;
      case 'conflict':
        if (job && job.id === ev.jobId) job.phase = 'conflict';
        conflict = {
          jobId: ev.jobId,
          conflictId: ev.conflictId,
          sourcePath: ev.sourcePath,
          targetPath: ev.targetPath,
          isDir: ev.isDir,
          applyToAll: false
        };
        break;
      case 'done': {
        const summary = ev.summary;
        const mode = activeJobClipboardMode;
        activeJobClipboardMode = null;
        conflict = null;
        job = null;
        if (mode === 'cut' && summary.failed === 0 && !summary.cancelled) {
          clipboard = null;
        }
        if (summary.cancelled || summary.failed > 0 || summary.skipped > 0) {
          modal = { type: 'summary', summary };
        } else {
          const n = summary.operation === 'move' ? summary.moved : summary.copied;
          const noun = n === 1 ? 'elemento' : 'elementos';
          const verb =
            summary.operation === 'move'
              ? n === 1
                ? 'movido'
                : 'movidos'
              : n === 1
                ? 'copiado'
                : 'copiados';
          showToast(`${n} ${noun} ${verb}`, 'success');
        }
        if (searchActive) rerunSearch();
        else if (location.kind === 'folder') loadFolder(location.path);
        break;
      }
      case 'failed':
        conflict = null;
        job = null;
        activeJobClipboardMode = null;
        modal = {
          type: 'errors',
          title: 'No se pudo completar la operación',
          message: ev.error.message,
          detail: ev.error.detail,
          errors: []
        };
        break;
    }
  }

  function cancelActiveJob() {
    if (!job) return;
    job.cancelling = true;
    const id = job.id;
    api.cancelOperation(id).catch(() => {});
  }

  async function resolveConflict(decision: ConflictDecision) {
    if (!conflict) return;
    const current = conflict;
    const apply = current.applyToAll;
    conflict = null;
    if (job && job.id === current.jobId) job.phase = 'running';
    try {
      await api.resolveJobConflict(current.jobId, current.conflictId, decision, apply);
    } catch (e) {
      showToast(normalizeError(e).message, 'error');
    }
  }

  async function updateClipboardAfterRename(oldPath: string, newPath: string) {
    if (!clipboard) return;
    const idx = clipboard.paths.findIndex((p) => p.toLowerCase() === oldPath.toLowerCase());
    if (idx >= 0) {
      const nextPaths = [...clipboard.paths];
      nextPaths[idx] = newPath;
      clipboard = { ...clipboard, paths: nextPaths };
    }
  }

  // ---------------- Menús ----------------

  function buildItemMenu(targets: Entry[]): MenuItem[] {
    const single = targets.length === 1 ? targets[0] : null;
    const items: MenuItem[] = [];
    if (location.kind === 'archive') {
      if (single) {
        items.push({
          id: 'open',
          label: single.kind === 'folder' ? 'Abrir carpeta' : 'Abrir',
          icon: single.kind === 'folder' ? 'folder' : 'file',
          action: () => openEntryItem(single)
        });
      }
      items.push({
        id: 'open-external',
        label: 'Abrir comprimido con app externa',
        icon: 'archive',
        action: () => openCurrentArchiveExternally()
      });
      return items;
    }
    if (single) {
      items.push({ id: 'open', label: 'Abrir', icon: single.kind === 'folder' ? 'folder' : 'file', action: () => openEntryItem(single) });
    }
    items.push(
      { id: 'copy', label: 'Copiar', icon: 'copy', action: () => copySelection('copy') },
      { id: 'cut', label: 'Cortar', icon: 'cut', action: () => copySelection('cut') }
    );
    if (single) {
      items.push({ id: 'rename', label: 'Renombrar', icon: 'rename', shortcut: 'F2', action: () => startRename(single) });
      if (single.kind === 'folder') {
        items.push({
          id: 'change-icon',
          label: 'Cambiar icono',
          icon: 'image',
          action: () => requestEditIcon(folderTargetKey(single.path), `Icono de ${single.name}`)
        });
      }
    }
    const allHidden = targets.every((t) => t.isHidden);
    items.push({
      id: 'toggle-hidden',
      label: allHidden ? 'Mostrar' : 'Ocultar',
      icon: allHidden ? 'eye' : 'eye-off',
      action: () => toggleHiddenForTargets()
    });
    items.push({ id: 'delete', label: 'Eliminar', icon: 'trash', shortcut: 'Delete', danger: true, action: () => requestDelete() });
    if (single) {
      items.push({ id: 'properties', label: 'Propiedades', icon: 'info', action: () => openProperties(single) });
    }
    return items;
  }

  function openItemContextMenu(entry: Entry, index: number, x: number, y: number) {
    activeIndex = index;
    clearMenusOnly();
    let targets: Entry[];
    if (!selection.has(entry.path)) {
      selection = new Set([entry.path]);
      anchorPath = entry.path;
      targets = [entry];
    } else {
      targets = selectionTargets();
    }
    const title = targets.length === 1 ? targets[0].name : `${targets.length} elementos`;
    menu = { x, y, title, items: buildItemMenu(targets) };
  }

  function openBackgroundContextMenu(x: number, y: number) {
    clearMenusOnly();
    const items: MenuItem[] = [
      { id: 'refresh', label: 'Actualizar', icon: 'refresh', shortcut: 'F5', action: () => refreshCurrent() },
      ...(location.kind === 'archive'
        ? [
            {
              id: 'open-external',
              label: 'Abrir comprimido con app externa',
              icon: 'archive',
              action: () => openCurrentArchiveExternally()
            }
          ]
        : []),
      {
        id: 'new-folder',
        label: 'Nueva carpeta',
        icon: 'folder-plus',
        disabled: searchActive || location.kind !== 'folder' || !!job,
        action: () => requestNewFolder()
      },
      {
        id: 'paste',
        label: 'Pegar',
        icon: 'paste',
        shortcut: 'Ctrl+V',
        disabled: !clipboard || searchActive || location.kind !== 'folder' || !!job,
        action: () => startPaste()
      },
      {
        id: 'select-all',
        label: 'Seleccionar todo',
        icon: 'select',
        shortcut: 'Ctrl+A',
        disabled: displayedEntries.length === 0,
        action: () => selectAllVisible()
      },
      {
        id: 'clear-selection',
        label: 'Limpiar selección',
        icon: 'close',
        disabled: selection.size === 0 && !selectionMode,
        action: () => exitSelectionMode()
      },
      { id: 'sort', label: 'Ordenar por', icon: 'list', action: () => openSortMenuAt(x, y) },
      {
        id: 'view',
        label: 'Vista',
        icon: 'grid',
        action: () => openViewMenuAt(x, y)
      },
      {
        id: 'folder-props',
        label: 'Propiedades de la carpeta',
        icon: 'info',
        disabled: location.kind !== 'folder' || searchActive,
        action: () => {
          if (location.kind === 'folder') openProperties(folderEntryFromPath(location.path));
        }
      },
      { id: 'settings', label: 'Configuración', icon: 'settings', action: () => openSettings() }
    ];
    menu = { x, y, title: '', items };
  }

  function buildMoreMenuItems(): MenuItem[] {
    const x = Math.max(8, window.innerWidth - 300);
    const y = Math.max(8, window.innerHeight - 420);
    return [
      { id: 'refresh', label: 'Actualizar', icon: 'refresh', shortcut: 'F5', action: () => refreshCurrent() },
      ...(location.kind === 'archive'
        ? [
            {
              id: 'open-external',
              label: 'Abrir comprimido con app externa',
              icon: 'archive',
              action: () => openCurrentArchiveExternally()
            }
          ]
        : []),
      {
        id: 'select-all',
        label: 'Seleccionar todo',
        icon: 'select',
        shortcut: 'Ctrl+A',
        disabled: displayedEntries.length === 0,
        action: () => selectAllVisible()
      },
      { id: 'sort', label: 'Ordenar por', icon: 'list', action: () => openSortMenuAt(x, y) },
      {
        id: 'view',
        label: 'Vista',
        icon: 'grid',
        disabled: location.kind !== 'folder',
        action: () => openViewMenuAt(x, y)
      },
      {
        id: 'folder-props',
        label: 'Propiedades de la carpeta',
        icon: 'info',
        disabled: location.kind !== 'folder' || searchActive,
        action: () => {
          if (location.kind === 'folder') openProperties(folderEntryFromPath(location.path));
        }
      },
      { id: 'settings', label: 'Configuración', icon: 'settings', action: () => openSettings() }
    ];
  }

  function buildSelectionMenuItems(): MenuItem[] {
    return [
      {
        id: 'select-all',
        label: 'Seleccionar todo',
        icon: 'select',
        shortcut: 'Ctrl+A',
        disabled: displayedEntries.length === 0,
        action: () => selectAllVisible()
      },
      {
        id: 'clear-selection',
        label: 'Limpiar selección',
        icon: 'close',
        disabled: selection.size === 0,
        action: () => clearSelectionState()
      },
      {
        id: 'toggle-hidden',
        label: selectionTargets().every((t) => t.isHidden) ? 'Mostrar' : 'Ocultar',
        icon: selectionTargets().every((t) => t.isHidden) ? 'eye' : 'eye-off',
        disabled: selection.size === 0,
        action: () => toggleHiddenForTargets()
      },
      {
        id: 'properties',
        label: 'Propiedades',
        icon: 'info',
        disabled: selection.size !== 1,
        action: () => {
          const targets = selectionTargets();
          if (targets.length === 1) openProperties(targets[0]);
        }
      },
      { id: 'exit-selection', label: 'Salir de selección', icon: 'arrow-left', action: () => exitSelectionMode() }
    ];
  }

  function openSortMenuAt(x: number, y: number) {
    const crit: { key: SortKey; label: string }[] = [
      { key: 'name', label: 'Nombre' },
      { key: 'dateModified', label: 'Fecha de modificación' },
      { key: 'size', label: 'Tamaño' },
      { key: 'type', label: 'Tipo' }
    ];
    const items: MenuItem[] = [
      ...crit.map((c) => ({
        id: `sort-${c.key}`,
        label: `${sortKey === c.key ? '✓ ' : ''}${c.label}`,
        icon: 'sort',
        action: () => changeSort(c.key, sortDirection)
      })),
      {
        id: 'sort-asc',
        label: `${sortDirection === 'asc' ? '✓ ' : ''}Ascendente`,
        icon: 'arrow-up',
        action: () => changeSort(sortKey, 'asc')
      },
      {
        id: 'sort-desc',
        label: `${sortDirection === 'desc' ? '✓ ' : ''}Descendente`,
        icon: 'chevron-down',
        action: () => changeSort(sortKey, 'desc')
      }
    ];
    menu = { x, y, title: 'Ordenar por', items };
  }

  function openSortMenuFromButton(e: MouseEvent) {
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    clearMenusOnly();
    openSortMenuAt(rect.left, rect.bottom + 4);
  }

  function setViewMode(mode: ViewMode) {
    viewMode = mode;
    closeMenus();
  }

  function cycleViewMode() {
    const idx = VIEW_OPTIONS.findIndex((opt) => opt.mode === viewMode);
    const next = VIEW_OPTIONS[(idx + 1) % VIEW_OPTIONS.length];
    setViewMode(next.mode);
  }

  function buildViewMenuItems(): MenuItem[] {
    const items: MenuItem[] = VIEW_OPTIONS.map((opt) => ({
      id: `view-${opt.mode}`,
      label: opt.label,
      icon: opt.icon,
      checked: viewMode === opt.mode,
      action: () => setViewMode(opt.mode)
    }));
    items.push(
      {
        id: 'show-extensions',
        label: 'Mostrar extensiones',
        icon: 'file',
        checked: settings.showExtensions,
        separatorBefore: true,
        action: () => {
          closeMenus();
          applySettingsPatch({ showExtensions: !settings.showExtensions });
        }
      },
      {
        id: 'show-hidden',
        label: 'Mostrar archivos ocultos',
        icon: 'eye',
        checked: settings.showHidden,
        action: () => {
          closeMenus();
          applySettingsPatch({ showHidden: !settings.showHidden });
        }
      }
    );
    return items;
  }

  function toggleDetailsPane() {
    showDetailsPane = !showDetailsPane;
    closeMenus();
  }

  function togglePreviewPane() {
    showPreviewPane = !showPreviewPane;
    closeMenus();
  }

  function openViewMenuAt(x: number, y: number) {
    menu = { x, y, title: 'Vista', items: buildViewMenuItems() };
  }

  function openViewMenuFromButton(anchor: HTMLElement) {
    const rect = anchor.getBoundingClientRect();
    clearMenusOnly();
    openViewMenuAt(rect.left, Math.max(8, rect.top - 430));
  }

  async function changeSort(key: SortKey, direction: SortDirection) {
    const prevKey = sortKey;
    const prevDir = sortDirection;
    sortKey = key;
    sortDirection = direction;
    try {
      settings = await api.updateSettings({ sortKey: key, sortDirection: direction });
    } catch (e) {
      sortKey = prevKey;
      sortDirection = prevDir;
      showToast(normalizeError(e).message, 'error');
    }
  }

  // ---------------- Ajustes ----------------

  async function applySettingsPatch(patch: SettingsPatch) {
    const prev = settings;
    settings = { ...settings, ...patch };
    try {
      settings = await api.updateSettings(patch);
      if (patch.showHidden !== undefined) {
        if (searchActive) rerunSearch();
        else if (location.kind === 'folder') loadFolder(location.path);
      }
    } catch (e) {
      settings = prev;
      showToast(normalizeError(e).message, 'error');
    }
  }

  // ---------------- Ruta editable ----------------

  function startEditPath() {
    if (location.kind !== 'folder') return;
    clearMenusOnly();
    editingPath = true;
    pathDraft = location.path;
    pathError = null;
    pathSuggestions = [];
    suggestionIndex = -1;
    tick().then(() => {
      pathInputEl?.focus();
      pathInputEl?.select();
    });
  }

  function cancelEditPath() {
    editingPath = false;
    pathError = null;
    pathSuggestions = [];
    suggestionIndex = -1;
    if (pathSuggestDebounce) {
      clearTimeout(pathSuggestDebounce);
      pathSuggestDebounce = null;
    }
  }

  function onPathInput(value: string) {
    pathDraft = value;
    pathError = null;
    suggestionIndex = -1;
    if (pathSuggestDebounce) clearTimeout(pathSuggestDebounce);
    const v = value.trim();
    if (!v) {
      pathSuggestions = [];
      return;
    }
    pathSuggestDebounce = setTimeout(async () => {
      pathSuggestDebounce = null;
      try {
        pathSuggestions = await api.getPathSuggestions(v, historyPaths, 8);
      } catch {
        pathSuggestions = [];
      }
    }, 150);
  }

  function onPathKeydown(e: KeyboardEvent) {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      if (pathSuggestions.length > 0) suggestionIndex = (suggestionIndex + 1) % pathSuggestions.length;
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      if (pathSuggestions.length > 0) {
        suggestionIndex = (suggestionIndex - 1 + pathSuggestions.length) % pathSuggestions.length;
      }
    } else if (e.key === 'Enter') {
      e.preventDefault();
      if (suggestionIndex >= 0 && pathSuggestions[suggestionIndex]) {
        chooseSuggestion(pathSuggestions[suggestionIndex]);
      } else {
        submitPath();
      }
    } else if (e.key === 'Escape') {
      e.preventDefault();
      cancelEditPath();
    }
  }

  function chooseSuggestion(s: PathSuggestion) {
    pathDraft = s.path;
    pathSuggestions = [];
    suggestionIndex = -1;
    submitPath(s.path);
  }

  async function submitPath(value?: string) {
    const input = (value ?? pathDraft).trim();
    if (!input) {
      pathError = 'Escribe una ruta.';
      return;
    }
    try {
      const res = await api.resolvePathInput(input);
      editingPath = false;
      pathSuggestions = [];
      pathError = null;
      if (res.kind === 'folder') {
        navigateTo(res.path);
      } else if (res.parentPath) {
        pendingSelectPath = res.path;
        navigateTo(res.parentPath);
      }
    } catch (e) {
      pathError = normalizeError(e).message || 'La ruta no existe o no es accesible.';
    }
  }

  // ---------------- Modales y operaciones ----------------

  function defaultNewFolderName(): string {
    const base = 'Nueva carpeta';
    const existing = new Set(entries.map((e) => e.name.toLowerCase()));
    if (!existing.has(base.toLowerCase())) return base;
    for (let i = 2; i < 1000; i++) {
      const candidate = `${base} (${i})`;
      if (!existing.has(candidate.toLowerCase())) return candidate;
    }
    return base;
  }

  function requestNewFolder() {
    if (location.kind !== 'folder' || searchActive || job) return;
    clearMenusOnly();
    modal = {
      type: 'newFolder',
      parentPath: location.path,
      value: defaultNewFolderName(),
      error: null,
      busy: false
    };
  }

  function startRename(entry: Entry) {
    if (location.kind === 'archive') return;
    clearMenusOnly();
    modal = {
      type: 'rename',
      path: entry.path,
      originalName: entry.name,
      value: entry.name,
      error: null,
      busy: false
    };
  }

  function requestRenameSelected() {
    const targets = selectionTargets();
    if (targets.length !== 1) {
      showToast('Selecciona un solo elemento para renombrar.', 'info');
      return;
    }
    startRename(targets[0]);
  }

  function requestDelete() {
    if (location.kind === 'archive') return;
    const targets = selectionTargets();
    if (targets.length === 0) return;
    clearMenusOnly();
    modal = {
      type: 'delete',
      paths: targets.map((t) => t.path),
      names: targets.map((t) => t.name),
      permanent: appInfo?.platform !== 'windows',
      busy: false,
      error: null
    };
  }

  function requestDeleteSelected() {
    if (selectionTargets().length === 0) return;
    requestDelete();
  }

  async function submitNewFolder() {
    if (!modal || modal.type !== 'newFolder' || modal.busy) return;
    const name = modal.value.trim();
    if (!name) {
      modal.error = 'El nombre no puede estar vacío.';
      return;
    }
    modal.busy = true;
    modal.error = null;
    const parentPath = modal.parentPath;
    try {
      const created = await api.createFolder(parentPath, name);
      modal = null;
      pendingSelectPath = created.path;
      if (searchActive) rerunSearch();
      else loadFolder(parentPath);
    } catch (e) {
      if (modal && modal.type === 'newFolder') {
        modal.busy = false;
        modal.error = normalizeError(e).message;
      }
    }
  }

  async function submitRename() {
    if (!modal || modal.type !== 'rename' || modal.busy) return;
    const newName = modal.value.trim();
    if (!newName) {
      modal.error = 'El nombre no puede estar vacío.';
      return;
    }
    const current = modal;
    current.busy = true;
    current.error = null;
    try {
      const renamed = await api.renameEntry(current.path, newName);
      await updateClipboardAfterRename(current.path, renamed.path);
      // Mantener el icono personalizado si se renombra una carpeta.
      try {
        const oldTarget = folderTargetKey(current.path);
        const newTarget = folderTargetKey(renamed.path);
        if (oldTarget !== newTarget && (settings.customIcons ?? []).some((c) => c.target === oldTarget)) {
          const nextIcons = settings.customIcons.map((c) =>
            c.target === oldTarget ? { ...c, target: newTarget } : c
          );
          settings = await api.updateSettings({ customIcons: nextIcons });
        }
      } catch {
        // El renombrado ya se realizó; si falla la migración del icono no se revierte.
      }
      modal = null;
      if (searchActive) {
        pendingSelectPath = null;
        rerunSearch();
      } else if (location.kind === 'folder') {
        pendingSelectPath = renamed.path;
        loadFolder(location.path);
      }
    } catch (e) {
      if (modal && modal.type === 'rename') {
        modal.busy = false;
        modal.error = normalizeError(e).message;
      }
    }
  }

  async function confirmDelete() {
    if (!modal || modal.type !== 'delete' || modal.busy) return;
    const current = modal;
    current.busy = true;
    current.error = null;
    try {
      const result = await api.deleteEntries(current.paths, !current.permanent);
      modal = null;
      clearSelectionState();
      if (searchActive) rerunSearch();
      else if (location.kind === 'folder') loadFolder(location.path);
      if (result.failed.length > 0) {
        modal = {
          type: 'errors',
          title: 'Algunos elementos no se pudieron eliminar',
          message: `${result.deleted.length} de ${current.paths.length} elementos se eliminaron correctamente.`,
          errors: result.failed
        };
      } else {
        showToast(
          `${result.deleted.length} ${result.deleted.length === 1 ? 'elemento eliminado' : 'elementos eliminados'}`,
          'success'
        );
      }
    } catch (e) {
      if (modal && modal.type === 'delete') {
        modal.busy = false;
        modal.error = normalizeError(e).message;
      }
    }
  }

  function folderEntryFromPath(path: string): Entry {
    return {
      path,
      name: baseName(path) || path,
      kind: 'folder',
      sizeBytes: 0,
      modifiedMs: null,
      createdMs: null,
      extension: null,
      isHidden: false,
      isReadOnly: false,
      canOpen: true
    };
  }

  function openProperties(entry: Entry) {
    if (location.kind === 'archive') return;
    clearMenusOnly();
    const target = entry.path;
    modal = {
      type: 'properties',
      entry,
      loading: true,
      props: null,
      folderProps: null,
      folderLoading: entry.kind === 'folder',
      error: null
    };
    api
      .getEntryProperties(target)
      .then((props) => {
        if (modal && modal.type === 'properties' && modal.entry.path === target) {
          modal.props = props;
          modal.loading = false;
        }
      })
      .catch((e) => {
        if (modal && modal.type === 'properties' && modal.entry.path === target) {
          modal.loading = false;
          modal.error = normalizeError(e).message;
        }
      });
    if (entry.kind === 'folder') {
      api
        .getFolderProperties(target)
        .then((fp) => {
          if (modal && modal.type === 'properties' && modal.entry.path === target) {
            modal.folderProps = fp;
            modal.folderLoading = false;
          }
        })
        .catch(() => {
          if (modal && modal.type === 'properties' && modal.entry.path === target) {
            modal.folderLoading = false;
          }
        });
    }
  }

  function closeModal() {
    if (!modal) return;
    if ('busy' in modal && modal.busy) return;
    modal = null;
  }

  function handleDialogKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      closeModal();
    }
  }

  // ---------------- Miniaturas ----------------

  function onNeedThumb(entry: Entry) {
    if (thumbMap[entry.path] || thumbPending.has(entry.path)) return;
    const path = entry.path;
    const p = api
      .getThumbnail(path, 256)
      .then((url) => {
        thumbMap = { ...thumbMap, [path]: url };
        thumbOrder.push(path);
        if (thumbOrder.length > 320) {
          const old = thumbOrder.shift();
          if (old) {
            const copy = { ...thumbMap };
            delete copy[old];
            thumbMap = copy;
          }
        }
      })
      .catch(() => {})
      .finally(() => {
        thumbPending.delete(path);
      });
    thumbPending.set(path, p);
  }

  // ---------------- Teclado ----------------

  async function minimizeWindow() {
    try {
      await getCurrentWindow().minimize();
    } catch {
      // Fuera de Tauri (preview web) no hay ventana nativa.
    }
  }

  async function toggleMaximizeWindow() {
    try {
      const win = getCurrentWindow();
      await win.toggleMaximize();
      isMaximized = await win.isMaximized();
    } catch {
      // Fuera de Tauri no hay ventana nativa.
    }
  }

  async function closeWindow() {
    try {
      await getCurrentWindow().close();
    } catch {
      // Fuera de Tauri no hay ventana nativa.
    }
  }

  function handleGlobalKeydown(e: KeyboardEvent) {
    const target = e.target as HTMLElement | null;
    const isTyping =
      !!target &&
      (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.isContentEditable);
    const ctrlAny = e.ctrlKey || e.metaKey;
    if (ctrlAny && e.key.toLowerCase() === 't') {
      e.preventDefault();
      newTab();
      return;
    }
    if (ctrlAny && e.key.toLowerCase() === 'w') {
      e.preventDefault();
      closeTab(activeTabId);
      return;
    }
    if (ctrlAny && e.key === 'Tab') {
      e.preventDefault();
      cycleTab(e.shiftKey ? -1 : 1);
      return;
    }
    if (e.key === 'Escape' && document.querySelector('.command-bar.open')) {
      return;
    }
    if (isTyping) return;
    if (modal || conflict || menu) return;
    if (target instanceof HTMLElement && target.closest('button') && (e.key === 'Enter' || e.key === ' ')) return;

    const ctrl = e.ctrlKey || e.metaKey;
    if (ctrl && e.key.toLowerCase() === 'l') {
      e.preventDefault();
      startEditPath();
      return;
    }
    if (ctrl && e.key.toLowerCase() === 'a') {
      if (location.kind !== 'settings') {
        e.preventDefault();
        selectAllVisible();
      }
      return;
    }
    if (ctrl && e.key.toLowerCase() === 'c') {
      if (selection.size > 0) {
        e.preventDefault();
        copySelection('copy');
      }
      return;
    }
    if (ctrl && e.key.toLowerCase() === 'x') {
      if (selection.size > 0) {
        e.preventDefault();
        copySelection('cut');
      }
      return;
    }
    if (ctrl && e.key.toLowerCase() === 'v') {
      if (clipboard && location.kind === 'folder' && !searchActive) {
        e.preventDefault();
        startPaste();
      }
      return;
    }
    if (e.key === 'F2') {
      e.preventDefault();
      requestRenameSelected();
      return;
    }
    if (e.key === 'Delete') {
      if (selection.size > 0) {
        e.preventDefault();
        requestDeleteSelected();
      }
      return;
    }
    if (e.key === 'F5') {
      e.preventDefault();
      refreshCurrent();
      return;
    }
    if (e.key === 'Enter') {
      if (activeIndex >= 0 && activeIndex < displayedEntries.length) {
        e.preventDefault();
        openEntryItem(displayedEntries[activeIndex]);
      }
      return;
    }
    // Selección incremental al escribir (como el Explorador de Windows), sin abrir búsqueda.
    if (
      !ctrl &&
      !e.altKey &&
      !e.isComposing &&
      e.key.length === 1 &&
      e.key !== ' ' &&
      !searchActive &&
      !selectionMode &&
      (location.kind === 'folder' || location.kind === 'archive') &&
      displayedEntries.length > 0 &&
      !document.querySelector('.command-bar.open')
    ) {
      e.preventDefault();
      handleTypeAhead(e.key);
      return;
    }
    if (e.key === ' ') {
      if (!ctrl && !e.altKey && typeAheadBuffer) {
        e.preventDefault();
        handleTypeAhead(' ');
        return;
      }
      if (activeIndex >= 0 && activeIndex < displayedEntries.length) {
        e.preventDefault();
        const entry = displayedEntries[activeIndex];
        toggleSelection(entry.path);
        anchorPath = entry.path;
      }
      return;
    }
    if (e.key === 'Escape') {
      if (typeAheadBuffer) {
        resetTypeAhead();
        return;
      }
      if (editingPath) cancelEditPath();
      else if (selectionMode) exitSelectionMode();
      else if (searchActive) exitSearch();
      else if (drawerOpen) drawerOpen = false;
      else if (selection.size > 0) clearSelectionState();
      return;
    }
    if (e.key === 'Backspace') {
      if (typeAheadBuffer) {
        e.preventDefault();
        typeAheadBuffer = typeAheadBuffer.slice(0, -1);
        if (typeAheadBuffer) {
          scheduleTypeAheadReset();
          applyTypeAhead(typeAheadBuffer);
        } else {
          resetTypeAhead();
        }
        return;
      }
      if (location.kind === 'folder' || location.kind === 'settings' || location.kind === 'archive') {
        e.preventDefault();
        goBack();
      }
      return;
    }
    if (e.altKey && e.key === 'ArrowLeft') {
      if (location.kind === 'folder' || location.kind === 'settings' || location.kind === 'archive') {
        e.preventDefault();
        goBack();
      }
    }
  }

  // ---------------- Ciclo de vida ----------------

  onMount(() => {
    const media = window.matchMedia('(prefers-color-scheme: dark)');
    systemDark = media.matches;
    const onMedia = (e: MediaQueryListEvent) => {
      systemDark = e.matches;
    };
    media.addEventListener('change', onMedia);
    window.addEventListener('keydown', handleGlobalKeydown);
    window.addEventListener('pointermove', handleRevealPointerMove, { passive: true });
    window.addEventListener('focus', refreshSystemAccent);
    refreshSystemAccent();

    let unlistenResize: (() => void) | null = null;
    (async () => {
      try {
        const win = getCurrentWindow();
        isMaximized = await win.isMaximized();
        unlistenResize = await win.onResized(async () => {
          try {
            isMaximized = await getCurrentWindow().isMaximized();
          } catch {
            // Ignorar si la ventana se está cerrando.
          }
        });
      } catch {
        // Modo web fuera de Tauri.
      }
    })();

    (async () => {
      try {
        const [s, locs, vols, info] = await Promise.all([
          api.getSettings(),
          api.getKnownLocations(),
          api.listVolumes(),
          api.getAppInfo()
        ]);
        const normalizedView = normalizeViewMode(s.defaultView);
        settings = { ...s, defaultView: normalizedView };
        sortKey = s.sortKey;
        sortDirection = s.sortDirection;
        viewMode = normalizedView;
        knownLocations = locs;
        volumes = vols;
        appInfo = info;
        try {
          const startupPath = await api.getStartupPath();
          if (startupPath) showFolder(startupPath, false);
        } catch {
          // Sin argumento de inicio o fuera de Tauri: se queda en Inicio.
        }
      } catch (e) {
        showToast(normalizeError(e).message, 'error');
      } finally {
        appReady = true;
      }
    })();

    volumesTimer = setInterval(() => {
      if (location.kind === 'home') refreshHome();
    }, 4000);

    accentTimer = setInterval(() => {
      if (settings.accentColor === 'system') refreshSystemAccent();
    }, 4000);

    return () => {
      media.removeEventListener('change', onMedia);
      window.removeEventListener('keydown', handleGlobalKeydown);
      window.removeEventListener('pointermove', handleRevealPointerMove);
      window.removeEventListener('focus', refreshSystemAccent);
      if (unlistenResize) unlistenResize();
      if (volumesTimer) clearInterval(volumesTimer);
      if (accentTimer) clearInterval(accentTimer);
      if (toastTimer) clearTimeout(toastTimer);
      if (pathSuggestDebounce) clearTimeout(pathSuggestDebounce);
      if (searchDebounce) clearTimeout(searchDebounce);
      if (typeAheadTimer) clearTimeout(typeAheadTimer);
      stopListing();
      stopSearchInternal();
      if (job) api.cancelOperation(job.id).catch(() => {});
    };
  });

  const resolvedDark = $derived(
    settings.theme === 'dark' || (settings.theme === 'system' && systemDark)
  );

  $effect(() => {
    const dark = resolvedDark;
    document.documentElement.dataset.theme = dark ? 'dark' : 'light';
    document.documentElement.style.colorScheme = dark ? 'dark' : 'light';
  });

  // Acrylic de Windows solo con el estilo Fluent 2; en W10M se limpia y el fondo es opaco.
  $effect(() => {
    const enabled = settings.uiStyle === 'fluent';
    const dark = resolvedDark;
    let cancelled = false;
    api
      .setWindowAcrylic(enabled, dark)
      .then((active) => {
        if (!cancelled) document.documentElement.dataset.acrylic = active ? 'on' : 'off';
      })
      .catch(() => {
        if (!cancelled) document.documentElement.dataset.acrylic = 'off';
      });
    return () => {
      cancelled = true;
    };
  });

  $effect(() => {
    document.documentElement.dataset.style = settings.uiStyle;
  });

  // Aplicar color de acento (sistema Windows o personalizado) como variables CSS.
  $effect(() => {
    const hex = resolvedAccent;
    const [r, g, b] = hexToRgb(hex);
    const style = document.documentElement.style;
    style.setProperty('--accent', hex);
    style.setProperty('--accent-rgb', `${r}, ${g}, ${b}`);
    style.setProperty('--accent-2', mixHex(hex, [255, 255, 255], 0.2));
    style.setProperty('--accent-hover', mixHex(hex, [255, 255, 255], 0.13));
    style.setProperty('--accent-pressed', mixHex(hex, [0, 0, 0], 0.16));
    const lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255;
    style.setProperty('--accent-ink', lum > 0.62 ? '#000000' : '#FFFFFF');
  });

  // Cargar data URLs de iconos .ico configurados.
  $effect(() => {
    for (const cfg of settings.customIcons ?? []) {
      if (cfg.icon.startsWith('file:')) loadIconSpec(cfg.icon);
    }
  });

  // Mantener sincronizados título/ubicación de la pestaña activa.
  $effect(() => {
    const kind = location.kind;
    const path = location.kind === 'folder' || location.kind === 'archive' ? location.path : null;
    const innerPath = location.kind === 'archive' ? location.innerPath : '';
    const title = currentTabTitle();
    const idx = tabs.findIndex((t) => t.id === activeTabId);
    if (idx >= 0) {
      const t = tabs[idx];
      if (t.kind !== kind || t.path !== path || t.innerPath !== innerPath || t.title !== title) {
        tabs[idx] = { ...t, kind, path, innerPath, title };
      }
    }
  });

  // Propiedades del panel de detalles: elemento seleccionado o carpeta actual si no hay selección.
  $effect(() => {
    if (!showDetailsPane) return;
    if (location.kind === 'archive') {
      paneReqSeq++;
      paneProps = null;
      paneFolderProps = null;
      paneLoading = false;
      return;
    }
    const target =
      selectedEntry ?? (location.kind === 'folder' ? folderEntryFromPath(location.path) : null);
    const seq = ++paneReqSeq;
    paneProps = null;
    paneFolderProps = null;
    if (!target) {
      paneLoading = false;
      return;
    }
    paneLoading = true;
    api
      .getEntryProperties(target.path)
      .then((p) => {
        if (seq === paneReqSeq) {
          paneProps = p;
          paneLoading = false;
        }
      })
      .catch(() => {
        if (seq === paneReqSeq) paneLoading = false;
      });
    if (target.kind === 'folder') {
      api
        .getFolderProperties(target.path)
        .then((fp) => {
          if (seq === paneReqSeq) paneFolderProps = fp;
        })
        .catch(() => {});
    }
  });

  // Miniatura para el panel de vista previa.
  $effect(() => {
    if (!showPreviewPane) return;
    const target = selectedEntry;
    if (
      location.kind !== 'archive' &&
      target &&
      target.kind === 'file' &&
      fileCategory(target) === 'image' &&
      !thumbMap[target.path]
    ) {
      onNeedThumb(target);
    }
  });

  let jobPercent = $derived.by(() => {
    if (!job || !job.totalBytes || job.totalBytes <= 0) return 0;
    return Math.max(0, Math.min(100, Math.round((job.doneBytes / job.totalBytes) * 100)));
  });

  let titleLabel = $derived.by(() => {
    if (location.kind === 'home') return 'Este equipo';
    if (location.kind === 'settings') return 'Configuración';
    if (searchActive) return 'Resultados de búsqueda';
    if (segments.length > 0) return segments[segments.length - 1].name;
    return baseName(location.path);
  });
</script>

{#snippet detailsContent()}
  {#if selectedEntry}
    {#if location.kind === 'archive'}
      <dl class="pane-props">
        <dt>Nombre</dt><dd>{selectedEntry.name}</dd>
        <dt>Ubicación</dt><dd class="break">{location.path}{#if location.innerPath} › {location.innerPath}{/if}</dd>
        <dt>Tipo</dt><dd>{selectedEntry.kind === 'folder' ? 'Carpeta (dentro del archivo)' : 'Archivo (dentro del archivo)'}</dd>
        <dt>Tamaño</dt>
        <dd>{selectedEntry.kind === 'folder' ? '—' : formatSize(selectedEntry.sizeBytes)}</dd>
        <dt>Modificado</dt><dd>{formatDate(selectedEntry.modifiedMs)}</dd>
        <dt>Atributos</dt><dd>Vista previa (sin extraer)</dd>
      </dl>
    {:else if paneLoading}
      <div class="pane-loading"><Icon name="spinner" size={20} class="spin" /> Cargando…</div>
    {:else if paneProps}
      <dl class="pane-props">
        <dt>Nombre</dt><dd>{paneProps.name}</dd>
        <dt>Ubicación</dt><dd class="break">{paneProps.parentPath}</dd>
        <dt>Tipo</dt><dd>{typeLabel(selectedEntry)}</dd>
        <dt>Tamaño</dt>
        <dd>
          {#if selectedEntry.kind === 'folder'}
            {#if paneFolderProps}
              {formatSize(paneFolderProps.sizeBytes)} ({paneFolderProps.itemCount} elementos)
            {:else}
              Calculando…
            {/if}
          {:else}
            {formatSize(paneProps.sizeBytes)} ({paneProps.sizeBytes} bytes)
          {/if}
        </dd>
        <dt>Modificado</dt><dd>{formatDate(paneProps.modifiedMs)}</dd>
        <dt>Creado</dt><dd>{formatDate(paneProps.createdMs)}</dd>
        {#if paneProps.isReadOnly}<dt>Atributos</dt><dd>Solo lectura</dd>{/if}
        {#if paneProps.isHidden}<dt>Atributos</dt><dd>Oculto</dd>{/if}
      </dl>
    {:else}
      <p class="muted pane-hint">No se pudieron cargar los detalles.</p>
    {/if}
  {:else if location.kind === 'folder'}
    {#if paneLoading}
      <div class="pane-loading"><Icon name="spinner" size={20} class="spin" /> Cargando…</div>
    {:else if paneProps}
      <dl class="pane-props">
        <dt>Nombre</dt><dd>{paneProps.name}</dd>
        <dt>Ubicación</dt><dd class="break">{paneProps.parentPath}</dd>
        <dt>Tipo</dt><dd>Carpeta</dd>
        <dt>Tamaño</dt>
        <dd>
          {#if paneFolderProps}
            {formatSize(paneFolderProps.sizeBytes)} ({paneFolderProps.itemCount} elementos)
          {:else}
            Calculando…
          {/if}
        </dd>
        <dt>Modificado</dt><dd>{formatDate(paneProps.modifiedMs)}</dd>
        <dt>Creado</dt><dd>{formatDate(paneProps.createdMs)}</dd>
        {#if paneProps.isReadOnly}<dt>Atributos</dt><dd>Solo lectura</dd>{/if}
        {#if paneProps.isHidden}<dt>Atributos</dt><dd>Oculto</dd>{/if}
      </dl>
    {:else}
      <p class="muted pane-hint">No se pudieron cargar los detalles.</p>
    {/if}
  {:else if location.kind === 'archive'}
    <dl class="pane-props">
      <dt>Nombre</dt>
      <dd>{location.innerPath ? location.innerPath.split('/').pop() : baseName(location.path)}</dd>
      <dt>Ubicación</dt><dd class="break">{location.path}{#if location.innerPath} › {location.innerPath}{/if}</dd>
      <dt>Tipo</dt><dd>{location.innerPath ? 'Carpeta dentro del archivo' : 'Archivo comprimido / imagen'}</dd>
      {#if activeArchiveListing}
        <dt>Formato</dt><dd>{activeArchiveListing.format}</dd>
        <dt>Contenido</dt>
        <dd>
          {activeArchiveListing.totalEntries}
          {activeArchiveListing.totalEntries === 1 ? 'elemento' : 'elementos'} · {formatSize(activeArchiveListing.totalBytes)}
        </dd>
        <dt>En esta carpeta</dt>
        <dd>{entries.length} {entries.length === 1 ? 'elemento' : 'elementos'}</dd>
      {/if}
    </dl>
  {:else}
    <p class="muted pane-hint">Selecciona un elemento para ver sus detalles.</p>
  {/if}
{/snippet}

<div class="app" class:drawer-open={drawerOpen}>
  <Sidebar
    expanded={drawerOpen}
    {knownLocations}
    {volumes}
    networkLocations={settings.networkLocations}
    currentPath={currentFolderPath}
    locationKind={location.kind}
    onToggle={() => (drawerOpen = !drawerOpen)}
    onHome={() => showHome(true)}
    onNavigate={(path) => navigateTo(path)}
    onAddNetwork={requestAddNetwork}
    onSettings={openSettings}
    onClose={() => (drawerOpen = false)}
    {iconForVolume}
    {iconForNetwork}
  />

  <div class="main">
    <div class="tab-strip" data-tauri-drag-region>
      <div class="tabs" role="tablist" aria-label="Pestañas">
        {#each tabs as tab (tab.id)}
          <div
            class="tab"
            class:active={tab.id === activeTabId}
            role="tab"
            aria-selected={tab.id === activeTabId}
            tabindex="0"
            title={tab.path ?? tab.title}
            onclick={() => switchTab(tab.id)}
            onkeydown={(e) => {
              if (e.key === 'Enter' || e.key === ' ') {
                e.preventDefault();
                switchTab(tab.id);
              }
            }}
          >
            <span class="tab-icon"><Icon name={tab.kind === 'home' ? 'home' : tab.kind === 'settings' ? 'settings' : tab.kind === 'archive' ? 'archive' : 'folder'} size={16} /></span>
            <span class="tab-title">{tab.title}</span>
            <button
              class="tab-close"
              onclick={(e) => {
                e.stopPropagation();
                closeTab(tab.id);
              }}
              aria-label={`Cerrar pestaña ${tab.title}`}
              title="Cerrar pestaña"
            >
              <Icon name="close" size={12} />
            </button>
          </div>
        {/each}
      </div>
      <button class="tab-new" onclick={newTab} aria-label="Nueva pestaña" title="Nueva pestaña (Ctrl+T)">
        <Icon name="plus" size={16} />
      </button>
      <div class="tab-drag-spacer" data-tauri-drag-region></div>
      <div class="window-controls" role="group" aria-label="Controles de ventana">
        <button class="win-btn" onclick={minimizeWindow} aria-label="Minimizar" title="Minimizar">
          <Icon name="minimize" size={14} />
        </button>
        <button
          class="win-btn"
          onclick={toggleMaximizeWindow}
          aria-label={isMaximized ? 'Restaurar' : 'Maximizar'}
          title={isMaximized ? 'Restaurar' : 'Maximizar'}
        >
          <Icon name={isMaximized ? 'restore' : 'maximize'} size={14} />
        </button>
        <button class="win-btn close" onclick={closeWindow} aria-label="Cerrar" title="Cerrar">
          <Icon name="close" size={16} />
        </button>
      </div>
    </div>

    <header class="app-header" data-tauri-drag-region>
      {#if canGoBack && !selectionMode && !searchActive && !editingPath}
        <button class="icon-btn" onclick={goBack} aria-label="Atrás" title="Atrás (Alt+Izq)">
          <Icon name="arrow-left" size={20} />
        </button>
      {/if}

      {#if selectionMode}
        <button class="icon-btn" onclick={exitSelectionMode} aria-label="Salir de selección" title="Salir de selección">
          <Icon name="close" size={20} />
        </button>
        <div class="header-title" data-tauri-drag-region>{selection.size} {selection.size === 1 ? 'seleccionado' : 'seleccionados'}</div>
      {:else if searchActive}
        <div class="search-box">
          <Icon name="search" size={18} />
          <input
            bind:this={searchInputEl}
            type="text"
            value={searchQuery}
            placeholder={`Buscar en ${searchRoot ?? ''}`}
            aria-label="Buscar"
            oninput={(e) => onSearchInput(e.currentTarget.value)}
            onkeydown={(e) => {
              if (e.key === 'Escape') {
                e.preventDefault();
                exitSearch();
              }
            }}
          />
          {#if searchLoading}<Icon name="spinner" size={18} class="spin" />{/if}
          <button class="icon-btn small" onclick={exitSearch} aria-label="Cerrar búsqueda">
            <Icon name="close" size={18} />
          </button>
        </div>
      {:else if editingPath}
        <div class="address-wrap">
          <input
            bind:this={pathInputEl}
            class="address-input"
            class:invalid={!!pathError}
            type="text"
            value={pathDraft}
            aria-label="Ruta"
            spellcheck="false"
            oninput={(e) => onPathInput(e.currentTarget.value)}
            onkeydown={onPathKeydown}
          />
          {#if pathError}<div class="address-error" role="alert">{pathError}</div>{/if}
          {#if pathSuggestions.length > 0}
            <div class="suggestions" role="listbox" aria-label="Sugerencias de ruta">
              {#each pathSuggestions as s, i (s.path)}
                <button
                  class="suggestion"
                  class:active={i === suggestionIndex}
                  role="option"
                  aria-selected={i === suggestionIndex}
                  onmousedown={(e) => {
                    e.preventDefault();
                    chooseSuggestion(s);
                  }}
                >
                  <Icon name={s.kind === 'history' ? 'clock' : 'folder'} size={16} />
                  <span>{s.label}</span>
                </button>
              {/each}
            </div>
          {/if}
        </div>
      {:else}
        {#if location.kind === 'home' || location.kind === 'settings'}
          <div class="header-title" data-tauri-drag-region>{titleLabel}</div>
        {:else if searchActive}
          <div class="header-title" data-tauri-drag-region>Resultados de búsqueda</div>
        {:else}
          <nav class="breadcrumb" aria-label="Ruta" data-tauri-drag-region>
            {#if segments.length > 0}
              {#each segments as seg, i (seg.path)}
                {#if i > 0}<span class="crumb-sep"><Icon name="chevron-right" size={14} /></span>{/if}
                <button
                  class="crumb"
                  class:root-archive={location.kind === 'archive' && i === 0}
                  onclick={() => (location.kind === 'archive' ? navigateArchiveInner(seg.path) : navigateTo(seg.path))}
                  title={location.kind === 'archive' ? (i === 0 ? location.path : seg.path) : seg.path}
                >
                  {#if location.kind === 'archive' && i === 0}<Icon name="archive" size={15} />{/if}
                  {seg.name}
                </button>
              {/each}
            {:else}
              <span class="crumb current">{titleLabel}</span>
            {/if}
          </nav>
        {/if}
        {#if (location.kind === 'folder' || location.kind === 'archive') && !searchActive}
          <div class="header-actions">
            <button class="icon-btn" onclick={goUp} disabled={!canGoUp} aria-label="Subir" title="Subir">
              <Icon name="arrow-up" size={20} />
            </button>
            {#if location.kind === 'folder'}
              <button class="icon-btn" onclick={startEditPath} aria-label="Editar ruta" title="Editar ruta (Ctrl+L)">
                <Icon name="edit" size={19} />
              </button>
            {:else}
              <button
                class="icon-btn"
                onclick={openCurrentArchiveExternally}
                aria-label="Abrir con app externa"
                title="Abrir con app externa"
              >
                <Icon name="file" size={19} />
              </button>
            {/if}
          </div>
        {/if}
      {/if}
    </header>

    {#if !isSettings && location.kind !== 'home'}
      <div class="sort-row">
        {#if location.kind === 'archive'}
          <div class="archive-banner" role="status">
            <span class="archive-banner-title">
              <Icon name="archive" size={16} />
              <span>
                {#if activeArchiveListing}
                  {activeArchiveListing.format} · {activeArchiveListing.totalEntries}
                  {activeArchiveListing.totalEntries === 1 ? 'elemento' : 'elementos'} · {formatSize(activeArchiveListing.totalBytes)}
                {:else if error}
                  No se pudo leer el archivo
                {:else}
                  Leyendo archivo…
                {/if}
              </span>
            </span>
            {#if activeArchiveListing?.truncated}
              <span class="archive-truncated">Mostrando los primeros {activeArchiveListing.entries.length} elementos</span>
            {/if}
            <span class="muted archive-banner-hint">Sin descomprimir · doble clic en un archivo para abrirlo</span>
          </div>
        {/if}
        {#if searchActive}
          <div class="scope-label">Resultados en <strong>{searchRoot}</strong>{#if searchDone} · {searchTotal} elementos{/if}</div>
        {/if}
        <div class="sort-actions">
          <button class="sort-button" onclick={openSortMenuFromButton}>
            Ordenar por: {sortLabels[sortKey]} {sortDirection === 'asc' ? '↑' : '↓'}
            <Icon name="chevron-down" size={16} />
          </button>
          {#if isDesktopPlatform}
            <button
              class="detail-toggle"
              class:active={showDetailsPane}
              onclick={toggleDetailsPane}
              aria-pressed={showDetailsPane}
              aria-label={showDetailsPane ? 'Ocultar panel de detalles' : 'Mostrar panel de detalles'}
              title={showDetailsPane ? 'Ocultar panel de detalles' : 'Mostrar panel de detalles'}
            >
              <Icon name="doc" size={16} />
              <span>Detalles</span>
            </button>
            <button
              class="detail-toggle"
              class:active={showPreviewPane}
              onclick={togglePreviewPane}
              aria-pressed={showPreviewPane}
              aria-label={showPreviewPane ? 'Ocultar panel de vista previa' : 'Mostrar panel de vista previa'}
              title={showPreviewPane ? 'Ocultar panel de vista previa' : 'Mostrar panel de vista previa'}
            >
              <Icon name="image" size={16} />
              <span>Vista previa</span>
            </button>
          {/if}
        </div>
      </div>
    {/if}

    <main class="content">
      {#if isSettings}
        <SettingsView
          {settings}
          {appInfo}
          onUpdate={applySettingsPatch}
          onAddNetwork={requestAddNetwork}
          onRemoveNetwork={removeNetwork}
          {resolvedAccent}
        />
      {:else}
        <div class="content-body">
          <div class="content-main">
            {#if isHome}
              <div class="sort-row home-sort">
                <span class="muted">Carpetas y unidades locales</span>
              </div>
              <HomeView
                {knownLocations}
                {volumes}
                networkLocations={settings.networkLocations}
                onNavigate={(path) => navigateTo(path)}
                onAddNetwork={requestAddNetwork}
                {iconForVolume}
                {iconForNetwork}
                onEditVolumeIcon={onEditVolumeIcon}
                onEditNetworkIcon={onEditNetworkIcon}
              />
            {:else if showContentFileArea}
              <FileArea
                entries={displayedEntries}
                {viewMode}
                loading={listLoading}
                error={listError}
                {searchActive}
                {searchLoading}
                {searchDone}
                {searchTruncated}
                {searchQuery}
                {searchSkipped}
                showExtensions={settings.showExtensions}
                selected={selection}
                {cutPaths}
                {selectionMode}
                {activeIndex}
                {thumbMap}
                resetToken={contentResetToken}
                {sortKey}
                {sortDirection}
                onOpen={(entry) => {
                  if (isDesktopPlatform) openEntryItem(entry);
                }}
                onActivate={handleActivate}
                onContextMenu={openItemContextMenu}
                onNeedThumb={onNeedThumb}
                onRetry={() => refreshCurrent()}
                onNewFolder={requestNewFolder}
                onKeydown={handleGlobalKeydown}
                onActiveChange={(idx) => (activeIndex = idx)}
                onBackgroundContextMenu={openBackgroundContextMenu}
                onMarqueeSelect={handleMarqueeSelect}
                onSortHeader={(key) =>
                  changeSort(key, sortKey === key && sortDirection === 'asc' ? 'desc' : 'asc')}
                iconForFolder={folderCustomIconView}
                errorTitle={location.kind === 'archive' ? 'No se pudo abrir el archivo' : 'No se pudo abrir esta carpeta'}
              />
            {/if}
          </div>

          {#if isDesktopPlatform && (showDetailsPane || showPreviewPane)}
            <aside class="side-pane" aria-label="Detalles y vista previa">
              {#if showPreviewPane}
                <section class="pane-section">
                  <h3>Vista previa</h3>
                  {#if selectedEntry}
                    {#if location.kind !== 'archive' && selectedEntry.kind === 'file' && fileCategory(selectedEntry) === 'image' && thumbMap[selectedEntry.path]}
                      <div class="preview-image">
                        <img src={thumbMap[selectedEntry.path]} alt={selectedEntry.name} />
                      </div>
                    {:else}
                      <div class="preview-placeholder">
                        <span class="type-icon type-{fileCategory(selectedEntry)}">
                          <Icon name={categoryIcon(selectedEntry)} size={76} />
                        </span>
                      </div>
                    {/if}
                    <div class="pane-title">{selectedEntry.name}</div>
                  {:else}
                    <p class="muted pane-hint">Selecciona un elemento para ver la vista previa.</p>
                  {/if}
                </section>
              {/if}

              {#if showDetailsPane}
                <section class="pane-section">
                  <h3>Detalles</h3>
                  {@render detailsContent()}
                </section>
              {/if}
            </aside>
          {/if}
        </div>
      {/if}
    </main>

    {#if job && !isSettings && !isHome}
      <div class="job-panel" role="status" aria-live="polite">
        <div class="job-head">
          <strong>{job.operation === 'move' ? 'Moviendo' : 'Copiando'}{job.phase === 'scanning' ? ' (analizando)' : '…'}</strong>
          <button class="btn small" onclick={cancelActiveJob} disabled={job.cancelling}>
            {job.cancelling ? 'Cancelando…' : 'Cancelar'}
          </button>
        </div>
        <div class="job-bar"><span style={`width:${jobPercent}%`}></span></div>
        <div class="job-meta">
          {#if job.totalBytes > 0}
            {formatSize(job.doneBytes)} de {formatSize(job.totalBytes)}
          {:else if job.totalItems > 0}
            {job.doneItems} de {job.totalItems} elementos
          {:else}
            Preparando…
          {/if}
        </div>
        {#if job.currentPath}<div class="job-current">{baseName(job.currentPath)}</div>{/if}
      </div>
    {/if}

    {#if !isSettings}
      <CommandBar
        mode={selectionMode ? 'selection' : 'normal'}
        selectedCount={selection.size}
        hasClipboard={!!clipboard}
        {searchActive}
        jobActive={!!job}
        isHome={isHome}
        isArchive={location.kind === 'archive'}
        secondaryItems={selectionMode ? buildSelectionMenuItems() : buildMoreMenuItems()}
        onSelectMode={enterSelectionMode}
        onNewFolder={requestNewFolder}
        onPaste={startPaste}
        onViewCycle={cycleViewMode}
        onViewMenu={openViewMenuFromButton}
        onSearch={enterSearch}
        onCopy={() => copySelection('copy')}
        onCut={() => copySelection('cut')}
        onRename={requestRenameSelected}
        onDelete={requestDeleteSelected}
      />
    {/if}
  </div>
</div>

{#if menu}
  <Menu items={menu.items} x={menu.x} y={menu.y} title={menu.title} onClose={closeMenus} />
{/if}

{#if modal}
  <div class="modal-backdrop">
    <div class="dialog" role="dialog" aria-modal="true" onkeydown={handleDialogKeydown} tabindex="-1">
      {#if modal.type === 'newFolder'}
        <h3>Nueva carpeta</h3>
        <p class="dialog-sub">Se creará en <strong>{modal.parentPath}</strong></p>
        <input
          class="text-input"
          class:invalid={!!modal.error}
          type="text"
          bind:value={modal.value}
          use:autofocus
          aria-label="Nombre de la carpeta"
          onkeydown={(e) => {
            if (e.key === 'Enter') {
              e.preventDefault();
              submitNewFolder();
            }
          }}
        />
        {#if modal.error}<div class="form-error" role="alert">{modal.error}</div>{/if}
        <div class="dialog-actions">
          <button class="btn" onclick={closeModal} disabled={modal.busy}>Cancelar</button>
          <button class="btn primary" onclick={submitNewFolder} disabled={modal.busy}>
            {modal.busy ? 'Creando…' : 'Crear'}
          </button>
        </div>
      {:else if modal.type === 'addNetwork'}
        <h3>Agregar ubicación de red</h3>
        <p class="dialog-sub">Escribe una ruta UNC, por ejemplo <strong>\\servidor\recurso</strong>, o una ruta de red montada.</p>
        <label class="field-label">Ruta de red</label>
        <input
          class="text-input"
          class:invalid={!!modal.error}
          type="text"
          bind:value={modal.path}
          placeholder="\\servidor\recurso"
          spellcheck="false"
          aria-label="Ruta de red"
          use:autofocus
          onkeydown={(e) => {
            if (e.key === 'Enter') {
              e.preventDefault();
              submitAddNetwork();
            }
          }}
        />
        <label class="field-label">Nombre (opcional)</label>
        <input
          class="text-input"
          type="text"
          bind:value={modal.name}
          placeholder="Se usa el nombre del recurso si se deja vacío"
          aria-label="Nombre de la ubicación de red"
          onkeydown={(e) => {
            if (e.key === 'Enter') {
              e.preventDefault();
              submitAddNetwork();
            }
          }}
        />
        {#if modal.error}<div class="form-error" role="alert">{modal.error}</div>{/if}
        <div class="dialog-actions">
          <button class="btn" onclick={closeModal} disabled={modal.busy}>Cancelar</button>
          <button class="btn primary" onclick={submitAddNetwork} disabled={modal.busy}>
            {modal.busy ? 'Agregando…' : 'Agregar'}
          </button>
        </div>
      {:else if modal.type === 'iconPicker'}
        <h3>Cambiar icono</h3>
        <p class="dialog-sub">{modal.title}</p>
        <div class="icon-picker-preview">
          {#if modal.target.startsWith('folder:') && !modal.icon}
            <img class="folder-glyph icon-picker-folder" src={folderIcon} alt="" />
          {:else}
            <CustomIcon
              view={viewForIconSpec(
                modal.icon,
                modal.target.startsWith('drive:')
                  ? 'drive'
                  : modal.target.startsWith('folder:')
                    ? 'folder'
                    : 'network'
              )}
              size={56}
            />
          {/if}
        </div>
        <label class="field-label">Iconos de la aplicación</label>
        <div class="icon-grid">
          {#each BUILTIN_ICONS as name}
            <button
              class="icon-choice"
              class:selected={modal.icon === `builtin:${name}`}
              onclick={() => chooseBuiltinIcon(name)}
              title={name}
              aria-label={name}
            >
              <Icon name={name} size={22} />
            </button>
          {/each}
        </div>
        <label class="field-label">Icono personalizado (.ico)</label>
        <div class="icon-file-row">
          <button class="btn" onclick={chooseIcoFile} disabled={modal.busy}>
            <Icon name="image" size={16} /> Elegir archivo .ico
          </button>
          {#if modal.icon?.startsWith('file:')}
            <span class="muted break">{modal.icon.slice(5)}</span>
          {/if}
        </div>
        {#if modal.error}<div class="form-error" role="alert">{modal.error}</div>{/if}
        <div class="dialog-actions">
          <button class="btn" onclick={closeModal} disabled={modal.busy}>Cancelar</button>
          <button class="btn" onclick={() => saveIconPicker(true)} disabled={modal.busy || !modal.icon}>
            Quitar icono
          </button>
          <button class="btn primary" onclick={() => saveIconPicker(false)} disabled={modal.busy}>
            {modal.busy ? 'Guardando…' : 'Guardar'}
          </button>
        </div>
      {:else if modal.type === 'riskyOpen'}
        <h3>¿Abrir archivo de riesgo?</h3>
        <p class="dialog-sub">
          <strong class="break">{modal.entry.name}</strong> es un tipo de archivo que puede ejecutar código o instalar software.
        </p>
        <p class="dialog-sub">
          Windows puede mostrar sus propias advertencias de seguridad. Ábrelo solo si confías en su origen.
        </p>
        {#if modal.archivePath}
          <p class="dialog-sub"><span class="muted">Comprimido:</span> <span class="break">{modal.archivePath}</span></p>
        {/if}
        {#if modal.error}<div class="form-error" role="alert">{modal.error}</div>{/if}
        <div class="dialog-actions">
          <button class="btn" onclick={closeModal} disabled={modal.busy}>Cancelar</button>
          <button class="btn danger" onclick={confirmRiskyOpen} disabled={modal.busy}>
            {modal.busy ? 'Abriendo…' : 'Abrir de todas formas'}
          </button>
        </div>
      {:else if modal.type === 'moveConfirm'}
        <h3>¿Mover {modal.paths.length} {modal.paths.length === 1 ? 'elemento' : 'elementos'}?</h3>
        <ul class="dialog-list">
          {#each modal.names.slice(0, 5) as name}
            <li>{name}</li>
          {/each}
          {#if modal.names.length > 5}<li>y {modal.names.length - 5} más</li>{/if}
        </ul>
        <p class="dialog-sub">Se moverán a <strong class="break">{modal.destPath}</strong>. Si ya existe un elemento con el mismo nombre, se pedirá confirmación antes de reemplazarlo.</p>
        {#if modal.error}<div class="form-error" role="alert">{modal.error}</div>{/if}
        <div class="dialog-actions">
          <button class="btn" onclick={closeModal}>Cancelar</button>
          <button class="btn primary" onclick={confirmMove}>Mover</button>
        </div>
      {:else if modal.type === 'rename'}
        <h3>Renombrar</h3>
        <input
          class="text-input"
          class:invalid={!!modal.error}
          type="text"
          bind:value={modal.value}
          use:selectStem={modal.originalName}
          aria-label="Nuevo nombre"
          onkeydown={(e) => {
            if (e.key === 'Enter') {
              e.preventDefault();
              submitRename();
            }
          }}
        />
        {#if modal.error}<div class="form-error" role="alert">{modal.error}</div>{/if}
        <div class="dialog-actions">
          <button class="btn" onclick={closeModal} disabled={modal.busy}>Cancelar</button>
          <button class="btn primary" onclick={submitRename} disabled={modal.busy}>
            {modal.busy ? 'Guardando…' : 'Guardar'}
          </button>
        </div>
      {:else if modal.type === 'delete'}
        <h3>¿Eliminar {modal.paths.length} {modal.paths.length === 1 ? 'elemento' : 'elementos'}?</h3>
        <ul class="dialog-list">
          {#each modal.names.slice(0, 5) as name}
            <li>{name}</li>
          {/each}
          {#if modal.names.length > 5}<li>y {modal.names.length - 5} más</li>{/if}
        </ul>
        <p class="dialog-sub">
          {#if modal.permanent}
            Se eliminarán de forma permanente. Esta acción no se puede deshacer.
          {:else}
            Se moverán a la Papelera de reciclaje.
          {/if}
        </p>
        {#if modal.error}<div class="form-error" role="alert">{modal.error}</div>{/if}
        <div class="dialog-actions">
          <button class="btn" onclick={closeModal} disabled={modal.busy}>Cancelar</button>
          <button class="btn danger" onclick={confirmDelete} disabled={modal.busy}>
            {modal.busy ? 'Eliminando…' : 'Eliminar'}
          </button>
        </div>
      {:else if modal.type === 'properties'}
        <h3>Propiedades</h3>
        {#if modal.error}
          <div class="form-error" role="alert">{modal.error}</div>
        {:else if modal.loading}
          <div class="state small-state"><Icon name="spinner" size={24} class="spin" /><p>Cargando…</p></div>
        {:else if modal.props}
          <dl class="props-grid">
            <dt>Nombre</dt><dd>{modal.props.name}</dd>
            <dt>Ubicación</dt><dd class="break">{modal.props.parentPath}</dd>
            <dt>Tipo</dt>
            <dd>
              {modal.props.kind === 'folder'
                ? 'Carpeta'
                : modal.props.extension
                  ? `Archivo ${modal.props.extension.toUpperCase()}`
                  : 'Archivo'}
            </dd>
            <dt>Tamaño</dt>
            <dd>
              {#if modal.props.kind === 'folder'}
                {#if modal.folderLoading}
                  Calculando…
                {:else if modal.folderProps}
                  {formatSize(modal.folderProps.sizeBytes)} ({modal.folderProps.itemCount} elementos)
                {:else}
                  —
                {/if}
              {:else}
                {formatSize(modal.props.sizeBytes)} ({modal.props.sizeBytes} bytes)
              {/if}
            </dd>
            <dt>Modificado</dt><dd>{formatDate(modal.props.modifiedMs)}</dd>
            <dt>Creado</dt><dd>{formatDate(modal.props.createdMs)}</dd>
            {#if modal.props.isReadOnly}<dt>Atributos</dt><dd>Solo lectura</dd>{/if}
            {#if modal.props.isHidden}<dt>Atributos</dt><dd>Oculto</dd>{/if}
          </dl>
        {/if}
        <div class="dialog-actions">
          <button class="btn primary" onclick={() => (modal = null)}>Cerrar</button>
        </div>
      {:else if modal.type === 'summary'}
        <h3>
          {modal.summary.cancelled
            ? 'Operación cancelada'
            : modal.summary.failed > 0
              ? 'Operación completada con errores'
              : 'Operación completada'}
        </h3>
        <p class="dialog-sub">
          {#if modal.summary.operation === 'move'}
            Movidos: {modal.summary.moved} · Omitidos: {modal.summary.skipped} · Con error: {modal.summary.failed}
          {:else}
            Copiados: {modal.summary.copied} · Omitidos: {modal.summary.skipped} · Con error: {modal.summary.failed}
          {/if}
        </p>
        {#if modal.summary.errors.length > 0}
          <ul class="error-list">
            {#each modal.summary.errors.slice(0, 12) as err}
              <li><strong>{err.message}</strong><span>{err.path}</span></li>
            {/each}
            {#if modal.summary.errors.length > 12}
              <li>y {modal.summary.errors.length - 12} errores más</li>
            {/if}
          </ul>
        {/if}
        <div class="dialog-actions">
          <button class="btn primary" onclick={() => (modal = null)}>Cerrar</button>
        </div>
      {:else if modal.type === 'errors'}
        <h3>{modal.title}</h3>
        <p class="dialog-sub">{modal.message}</p>
        {#if modal.errors.length > 0}
          <ul class="error-list">
            {#each modal.errors.slice(0, 12) as err}
              <li><strong>{err.message}</strong><span>{err.path}</span></li>
            {/each}
          </ul>
        {/if}
        {#if modal.detail}<details class="error-detail"><summary>Detalle técnico</summary><code>{modal.detail}</code></details>{/if}
        <div class="dialog-actions">
          <button class="btn primary" onclick={() => (modal = null)}>Cerrar</button>
        </div>
      {/if}
    </div>
  </div>
{/if}

{#if conflict}
  <div class="modal-backdrop">
    <div class="dialog conflict-dialog" role="alertdialog" aria-modal="true" tabindex="-1">
      <h3>Ya existe un elemento con este nombre</h3>
      <p class="dialog-sub">
        <strong>{baseName(conflict.targetPath)}</strong> ya existe en el destino. Elige cómo continuar; no se
        reemplazará ningún archivo sin tu confirmación.
      </p>
      <div class="conflict-paths">
        <span>Origen: <code class="break">{conflict.sourcePath}</code></span>
        <span>Destino: <code class="break">{conflict.targetPath}</code></span>
      </div>
      <label class="check-row">
        <input type="checkbox" bind:checked={conflict.applyToAll} />
        Aplicar a todos los conflictos de esta operación
      </label>
      <div class="conflict-actions">
        <button class="btn primary" onclick={() => resolveConflict('replace')}>Reemplazar</button>
        <button class="btn" onclick={() => resolveConflict('keepBoth')}>Conservar ambos</button>
        <button class="btn" onclick={() => resolveConflict('skip')}>Omitir</button>
        <button class="btn danger" onclick={() => resolveConflict('cancel')}>Cancelar operación</button>
      </div>
    </div>
  </div>
{/if}

{#if toast}
  <div class="toast" class:toast-error={toast.kind === 'error'} class:toast-success={toast.kind === 'success'} role="status" aria-live="polite">
    {toast.message}
  </div>
{/if}
