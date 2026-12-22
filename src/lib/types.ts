export type EntryKind = 'folder' | 'file' | 'symlink' | 'other';

export interface Entry {
  path: string;
  name: string;
  kind: EntryKind;
  sizeBytes: number;
  modifiedMs: number | null;
  createdMs: number | null;
  extension: string | null;
  isHidden: boolean;
  isReadOnly: boolean;
  canOpen: boolean;
}

export type VolumeKind = 'internal' | 'sdCard' | 'fixed' | 'removable' | 'other';

export interface VolumeInfo {
  id: string;
  mountPath: string;
  label: string;
  kind: VolumeKind;
  totalBytes: number | null;
  freeBytes: number | null;
  isReady: boolean;
}

export interface KnownLocation {
  id: string;
  titleKey: string;
  path: string;
  kind: string;
}

export interface PathSegment {
  name: string;
  path: string;
}

export interface PathResolution {
  kind: 'folder' | 'file';
  path: string;
  parentPath: string | null;
}

export interface PathSuggestion {
  path: string;
  label: string;
  kind: 'history' | 'folder';
}

export interface AppError {
  code: string;
  message: string;
  detail?: string;
}

export interface ArchiveEntry {
  path: string;
  name: string;
  isDir: boolean;
  sizeBytes: number;
  modifiedMs: number | null;
  encrypted: boolean;
}

export interface ArchiveListing {
  format: string;
  entries: ArchiveEntry[];
  totalEntries: number;
  totalBytes: number;
  truncated: boolean;
}

export interface DeleteResult {
  deleted: string[];
  failed: OpErrorItem[];
}

export interface OpErrorItem {
  path: string;
  message: string;
  code: string;
}

export interface EntryProperties {
  name: string;
  path: string;
  parentPath: string;
  kind: EntryKind;
  sizeBytes: number;
  modifiedMs: number | null;
  createdMs: number | null;
  isReadOnly: boolean;
  isHidden: boolean;
  extension: string | null;
}

export interface FolderProperties {
  itemCount: number;
  folderCount: number;
  fileCount: number;
  sizeBytes: number;
  skipped: number;
}

export interface JobSummary {
  operation: 'copy' | 'move';
  copied: number;
  moved: number;
  skipped: number;
  failed: number;
  errors: OpErrorItem[];
  cancelled: boolean;
}

export type ConflictDecision = 'replace' | 'keepBoth' | 'skip' | 'cancel';

export type ListEvent =
  | { type: 'started'; listingId: number; path: string; segments: PathSegment[] }
  | { type: 'batch'; listingId: number; entries: Entry[] }
  | { type: 'done'; listingId: number; total: number }
  | { type: 'error'; listingId: number; error: AppError }
  | { type: 'cancelled'; listingId: number };

export type SearchEvent =
  | { type: 'started'; searchId: number; rootPath: string; query: string }
  | { type: 'batch'; searchId: number; entries: Entry[] }
  | { type: 'done'; searchId: number; total: number; truncated: boolean; skippedDirs: number }
  | { type: 'error'; searchId: number; error: AppError }
  | { type: 'cancelled'; searchId: number };

export type JobEvent =
  | { type: 'scanning'; jobId: number; operation: string; totalItems: number; totalBytes: number }
  | {
      type: 'progress';
      jobId: number;
      operation: string;
      doneItems: number;
      totalItems: number;
      doneBytes: number;
      totalBytes: number;
      currentPath: string | null;
    }
  | {
      type: 'conflict';
      jobId: number;
      conflictId: number;
      sourcePath: string;
      targetPath: string;
      isDir: boolean;
    }
  | { type: 'done'; jobId: number; summary: JobSummary }
  | { type: 'failed'; jobId: number; error: AppError };

export type ThemeMode = 'system' | 'dark' | 'light';
export type SortKey = 'name' | 'dateModified' | 'size' | 'type';
export type SortDirection = 'asc' | 'desc';
export type ViewMode =
  | 'icons-xl'
  | 'icons-lg'
  | 'icons-md'
  | 'icons-sm'
  | 'list'
  | 'details'
  | 'tiles'
  | 'content';
export type UiStyle = 'w10m' | 'fluent';

export interface NetworkLocation {
  id: string;
  name: string;
  path: string;
}

export interface CustomIconConfig {
  target: string;
  icon: string;
}

export interface Settings {
  schemaVersion: number;
  theme: ThemeMode;
  showHidden: boolean;
  showExtensions: boolean;
  defaultView: ViewMode;
  sortKey: SortKey;
  sortDirection: SortDirection;
  uiStyle: UiStyle;
  accentColor: string;
  networkLocations: NetworkLocation[];
  customIcons: CustomIconConfig[];
}

export interface SettingsPatch {
  theme?: ThemeMode;
  showHidden?: boolean;
  showExtensions?: boolean;
  defaultView?: ViewMode;
  sortKey?: SortKey;
  sortDirection?: SortDirection;
  uiStyle?: UiStyle;
  accentColor?: string;
  networkLocations?: NetworkLocation[];
  customIcons?: CustomIconConfig[];
}

export interface AppInfo {
  version: string;
  platform: string;
}

export interface MenuItem {
  id: string;
  label: string;
  icon?: string;
  shortcut?: string;
  disabled?: boolean;
  danger?: boolean;
  checked?: boolean;
  separatorBefore?: boolean;
  action: () => void;
}

export const DEFAULT_SETTINGS: Settings = {
  schemaVersion: 1,
  theme: 'system',
  showHidden: false,
  showExtensions: true,
  defaultView: 'list',
  sortKey: 'name',
  sortDirection: 'asc',
  uiStyle: 'w10m',
  accentColor: 'system',
  networkLocations: [],
  customIcons: []
};

export const KNOWN_TITLES: Record<string, string> = {
  'known.desktop': 'Escritorio',
  'known.documents': 'Documentos',
  'known.downloads': 'Descargas',
  'known.music': 'Música',
  'known.pictures': 'Imágenes',
  'known.videos': 'Videos'
};

export const KNOWN_ICONS: Record<string, string> = {
  desktop: 'monitor',
  documents: 'doc',
  downloads: 'download',
  music: 'music',
  pictures: 'image',
  videos: 'video'
};
