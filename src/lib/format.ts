import type { Entry, SortDirection, SortKey } from './types';

const collator = new Intl.Collator('es-MX', { numeric: true, sensitivity: 'base' });

export function formatSize(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return '0 B';
  if (bytes < 1024) return `${bytes} B`;
  const units = ['KB', 'MB', 'GB', 'TB'];
  let value = bytes / 1024;
  let i = 0;
  while (value >= 1024 && i < units.length - 1) {
    value /= 1024;
    i++;
  }
  let decimals: number;
  if (value >= 100) decimals = 0;
  else if (value >= 10) decimals = 1;
  else decimals = 2;
  return `${value.toFixed(decimals)} ${units[i]}`;
}

export function formatDate(ms: number | null | undefined): string {
  if (ms === null || ms === undefined) return '—';
  const d = new Date(ms);
  if (Number.isNaN(d.getTime())) return '—';
  const dd = String(d.getDate()).padStart(2, '0');
  const mm = String(d.getMonth() + 1).padStart(2, '0');
  const yyyy = d.getFullYear();
  return `${dd}.${mm}.${yyyy}`;
}

export function splitStemExt(name: string): [string, string] {
  const idx = name.lastIndexOf('.');
  if (idx > 0 && idx < name.length - 1) {
    return [name.slice(0, idx), name.slice(idx)];
  }
  return [name, ''];
}

export function displayName(entry: Entry, showExtensions: boolean): string {
  if (showExtensions || entry.kind !== 'file') return entry.name;
  const [stem, ext] = splitStemExt(entry.name);
  return ext ? stem : entry.name;
}

export type FileCategory =
  | 'folder'
  | 'image'
  | 'video'
  | 'audio'
  | 'document'
  | 'archive'
  | 'code'
  | 'file';

const IMAGE_EXT = ['jpg', 'jpeg', 'png', 'gif', 'webp', 'bmp', 'ico', 'tif', 'tiff', 'svg', 'avif', 'heic'];
const VIDEO_EXT = ['mp4', 'mkv', 'avi', 'mov', 'wmv', 'webm', 'flv', 'm4v', 'mpg', 'mpeg'];
const AUDIO_EXT = ['mp3', 'wav', 'flac', 'aac', 'ogg', 'm4a', 'wma', 'opus'];
const DOC_EXT = ['pdf', 'doc', 'docx', 'xls', 'xlsx', 'ppt', 'pptx', 'txt', 'rtf', 'odt', 'csv', 'md'];
const ARCHIVE_EXT = ['zip', 'rar', '7z', 'tar', 'gz', 'bz2', 'xz', 'iso'];
const CODE_EXT = ['js', 'ts', 'rs', 'json', 'html', 'css', 'py', 'cs', 'java', 'c', 'cpp', 'h', 'xml', 'yml', 'yaml', 'toml'];

// Extensiones que pueden ejecutar código o instalar software: requieren confirmación extra al abrir.
const HIGH_RISK_EXT = [
  'exe',
  'com',
  'bat',
  'cmd',
  'scr',
  'pif',
  'msi',
  'msp',
  'ps1',
  'psm1',
  'vbs',
  'vbe',
  'js',
  'jse',
  'wsf',
  'wsh',
  'hta',
  'lnk',
  'reg',
  'dll',
  'cpl',
  'jar',
  'scf',
  'url',
  'inf',
  'appref-ms',
  'docm',
  'dotm',
  'xlsm',
  'xltm',
  'pptm',
  'potm'
];

export function isHighRiskFile(name: string): boolean {
  const idx = name.lastIndexOf('.');
  if (idx <= 0 || idx >= name.length - 1) return false;
  const ext = name.slice(idx + 1).toLowerCase();
  return HIGH_RISK_EXT.includes(ext);
}

export function fileCategory(entry: Entry): FileCategory {
  if (entry.kind === 'folder') return 'folder';
  const ext = (entry.extension ?? '').toLowerCase();
  if (IMAGE_EXT.includes(ext)) return 'image';
  if (VIDEO_EXT.includes(ext)) return 'video';
  if (AUDIO_EXT.includes(ext)) return 'audio';
  if (DOC_EXT.includes(ext)) return 'document';
  if (ARCHIVE_EXT.includes(ext)) return 'archive';
  if (CODE_EXT.includes(ext)) return 'code';
  return 'file';
}

export function typeLabel(entry: Entry): string {
  if (entry.kind === 'folder') return 'Carpeta de archivos';
  if (entry.kind === 'symlink') return 'Acceso directo';
  const ext = (entry.extension ?? '').toUpperCase();
  switch (fileCategory(entry)) {
    case 'image':
      return ext ? `Imagen ${ext}` : 'Imagen';
    case 'video':
      return ext ? `Video ${ext}` : 'Video';
    case 'audio':
      return ext ? `Audio ${ext}` : 'Audio';
    case 'document':
      return ext ? `Documento ${ext}` : 'Documento';
    case 'archive':
      return ext ? `Archivo comprimido ${ext}` : 'Archivo comprimido';
    case 'code':
      return ext ? `Código ${ext}` : 'Código';
    default:
      return ext ? `Archivo ${ext}` : 'Archivo';
  }
}

export function categoryIcon(entry: Entry): string {
  switch (fileCategory(entry)) {
    case 'folder':
      return 'folder';
    case 'image':
      return 'image';
    case 'video':
      return 'video';
    case 'audio':
      return 'music';
    case 'document':
      return 'doc';
    case 'archive':
      return 'archive';
    case 'code':
      return 'code';
    default:
      return 'file';
  }
}

export function sortEntries(
  entries: Entry[],
  key: SortKey,
  direction: SortDirection
): Entry[] {
  const dir = direction === 'asc' ? 1 : -1;
  const cmpName = (a: Entry, b: Entry) => collator.compare(a.name, b.name);
  const compareValues = (a: Entry, b: Entry): number => {
    switch (key) {
      case 'name':
        return cmpName(a, b);
      case 'dateModified': {
        const av = a.modifiedMs;
        const bv = b.modifiedMs;
        if (av === null && bv === null) return 0;
        if (av === null) return 1;
        if (bv === null) return -1;
        return av - bv;
      }
      case 'size': {
        if (a.sizeBytes === b.sizeBytes) return cmpName(a, b);
        return a.sizeBytes - b.sizeBytes;
      }
      case 'type': {
        const ae = (a.extension ?? '').toLowerCase();
        const be = (b.extension ?? '').toLowerCase();
        const c = collator.compare(ae, be);
        return c !== 0 ? c : cmpName(a, b);
      }
    }
  };
  return [...entries].sort((a, b) => {
    const aFolder = a.kind === 'folder';
    const bFolder = b.kind === 'folder';
    if (aFolder !== bFolder) return aFolder ? -1 : 1;
    let c = compareValues(a, b);
    if (key !== 'name') {
      // En fecha/tamaño, el desempate estable usa el nombre para evitar saltos.
      if (c === 0) c = cmpName(a, b);
    }
    if (key === 'dateModified') {
      // Los nulos siempre al final, sin invertirlos con la dirección.
      const an = a.modifiedMs === null;
      const bn = b.modifiedMs === null;
      if (an !== bn) return an ? 1 : -1;
    }
    return c * dir;
  });
}

export function parentOfSegment(segments: { name: string; path: string }[]): string | null {
  if (segments.length <= 1) return null;
  return segments[segments.length - 2].path;
}

export function joinPath(parent: string, name: string): string {
  if (parent.endsWith('\\') || parent.endsWith('/')) return parent + name;
  const sep = parent.includes('\\') || /^[A-Za-z]:/.test(parent) ? '\\' : '/';
  return parent + sep + name;
}

export function baseName(path: string): string {
  const trimmed = path.replace(/[\\/]+$/, '');
  const idx = Math.max(trimmed.lastIndexOf('\\'), trimmed.lastIndexOf('/'));
  return idx >= 0 ? trimmed.slice(idx + 1) : trimmed;
}
