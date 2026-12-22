import { Channel, invoke } from '@tauri-apps/api/core';
import type {
  AppError,
  AppInfo,
  ArchiveListing,
  ConflictDecision,
  DeleteResult,
  Entry,
  EntryProperties,
  FolderProperties,
  JobEvent,
  JobSummary,
  KnownLocation,
  ListEvent,
  PathResolution,
  PathSuggestion,
  SearchEvent,
  Settings,
  SettingsPatch,
  VolumeInfo
} from './types';

export function normalizeError(err: unknown): AppError {
  if (err && typeof err === 'object') {
    const e = err as Record<string, unknown>;
    if (typeof e.message === 'string') {
      return {
        code: typeof e.code === 'string' ? e.code : 'io',
        message: e.message,
        detail: typeof e.detail === 'string' ? e.detail : undefined
      };
    }
  }
  if (typeof err === 'string') return { code: 'io', message: err };
  return { code: 'io', message: 'Ocurrió un error inesperado.' };
}

export async function getKnownLocations(): Promise<KnownLocation[]> {
  return invoke('get_known_locations');
}

export async function listVolumes(): Promise<VolumeInfo[]> {
  return invoke('list_volumes');
}

export async function cancelOperation(id: number): Promise<void> {
  await invoke('cancel_operation', { id });
}

export async function resolvePathInput(input: string): Promise<PathResolution> {
  return invoke('resolve_path_input', { input });
}

export async function getPathSuggestions(
  input: string,
  history: string[],
  limit = 8
): Promise<PathSuggestion[]> {
  return invoke('get_path_suggestions', { input, history, limit });
}

export async function createFolder(parentPath: string, name: string): Promise<Entry> {
  return invoke('create_folder', { parentPath, name });
}

export async function renameEntry(path: string, newName: string): Promise<Entry> {
  return invoke('rename_entry', { path, newName });
}

export async function deleteEntries(paths: string[], toTrash: boolean): Promise<DeleteResult> {
  return invoke('delete_entries', { paths, toTrash });
}

export async function getEntryProperties(path: string): Promise<EntryProperties> {
  return invoke('get_entry_properties', { path });
}

export async function getFolderProperties(path: string): Promise<FolderProperties> {
  return invoke('get_folder_properties', { path });
}

export async function getThumbnail(path: string, dimension = 160): Promise<string> {
  return invoke('get_thumbnail', { path, dimension });
}

export async function openEntry(path: string): Promise<void> {
  await invoke('open_entry', { path });
}

export async function setEntryHidden(path: string, hidden: boolean): Promise<Entry> {
  return invoke('set_entry_hidden', { path, hidden });
}

export async function getIconDataUrl(path: string): Promise<string> {
  return invoke('get_icon_data_url', { path });
}

export async function listArchive(path: string): Promise<ArchiveListing> {
  return invoke('list_archive', { path });
}

export async function extractArchiveEntry(path: string, entryPath: string): Promise<string> {
  return invoke('extract_archive_entry', { path, entryPath });
}

export async function getSystemAccent(): Promise<string> {
  return invoke('get_system_accent');
}

export async function setWindowAcrylic(enabled: boolean, dark: boolean): Promise<boolean> {
  return invoke('set_window_acrylic', { enabled, dark });
}

export async function getSettings(): Promise<Settings> {
  return invoke('get_settings');
}

export async function updateSettings(patch: SettingsPatch): Promise<Settings> {
  return invoke('update_settings', { patch });
}

export async function getAppInfo(): Promise<AppInfo> {
  return invoke('get_app_info');
}

export async function getStartupPath(): Promise<string | null> {
  return invoke('get_startup_path');
}

export async function resolveJobConflict(
  jobId: number,
  conflictId: number,
  decision: ConflictDecision,
  applyToAll: boolean
): Promise<void> {
  await invoke('resolve_job_conflict', { jobId, conflictId, decision, applyToAll });
}

export function startListing(
  path: string,
  showHidden: boolean,
  onEvent: (event: ListEvent) => void
): Promise<number> {
  const channel = new Channel<ListEvent>();
  channel.onmessage = onEvent;
  return invoke('start_listing', { path, showHidden, channel });
}

export function startSearch(
  rootPath: string,
  query: string,
  showHidden: boolean,
  onEvent: (event: SearchEvent) => void
): Promise<number> {
  const channel = new Channel<SearchEvent>();
  channel.onmessage = onEvent;
  return invoke('start_search', { rootPath, query, showHidden, channel });
}

export function startCopy(
  sources: string[],
  destDir: string,
  onEvent: (event: JobEvent) => void
): Promise<number> {
  const channel = new Channel<JobEvent>();
  channel.onmessage = onEvent;
  return invoke('start_copy', { sources, destDir, channel });
}

export function startMove(
  sources: string[],
  destDir: string,
  onEvent: (event: JobEvent) => void
): Promise<number> {
  const channel = new Channel<JobEvent>();
  channel.onmessage = onEvent;
  return invoke('start_move', { sources, destDir, channel });
}

export type { JobSummary };
