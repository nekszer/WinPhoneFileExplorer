import { describe, expect, it } from 'vitest';
import { displayName, formatSize, isHighRiskFile, sortEntries, splitStemExt } from './format';
import type { Entry } from './types';

function entry(partial: Partial<Entry> & { name: string }): Entry {
  return {
    path: 'C:\\tmp\\' + partial.name,
    kind: 'file',
    sizeBytes: 0,
    modifiedMs: null,
    createdMs: null,
    extension: null,
    isHidden: false,
    isReadOnly: false,
    canOpen: true,
    ...partial
  };
}

describe('formatSize', () => {
  it('formats bytes and units like the reference UI', () => {
    expect(formatSize(0)).toBe('0 B');
    expect(formatSize(512)).toBe('512 B');
    expect(formatSize(1024)).toBe('1.00 KB');
    expect(formatSize(247 * 1024)).toBe('247 KB');
    expect(formatSize(2.24 * 1024 * 1024)).toBe('2.24 MB');
    expect(formatSize(13 * 1024 * 1024 * 1024)).toBe('13.0 GB');
  });
});

describe('split/display names', () => {
  it('handles multiple dots and dotfiles', () => {
    expect(splitStemExt('a.tar.gz')).toEqual(['a.tar', '.gz']);
    expect(splitStemExt('.gitignore')).toEqual(['.gitignore', '']);
    expect(displayName(entry({ name: 'foto.jpg', extension: 'jpg' }), false)).toBe('foto');
    expect(displayName(entry({ name: '.gitignore' }), false)).toBe('.gitignore');
    expect(displayName(entry({ name: 'Carpeta', kind: 'folder' }), false)).toBe('Carpeta');
  });
});

describe('isHighRiskFile', () => {
  it('flags executables, scripts, installers and macro documents', () => {
    expect(isHighRiskFile('setup.exe')).toBe(true);
    expect(isHighRiskFile('run.BAT')).toBe(true);
    expect(isHighRiskFile('script.ps1')).toBe(true);
    expect(isHighRiskFile('access.lnk')).toBe(true);
    expect(isHighRiskFile('reporte.docm')).toBe(true);
    expect(isHighRiskFile('tool.appref-ms')).toBe(true);
  });

  it('allows regular documents, images, archives and files without extension', () => {
    expect(isHighRiskFile('foto.png')).toBe(false);
    expect(isHighRiskFile('notas.txt')).toBe(false);
    expect(isHighRiskFile('archivo.zip')).toBe(false);
    expect(isHighRiskFile('LEEME')).toBe(false);
    expect(isHighRiskFile('.gitignore')).toBe(false);
  });
});

describe('sortEntries', () => {
  const folder = entry({ name: 'Zetas', kind: 'folder' });
  const file2 = entry({ name: 'Archivo 2.txt', extension: 'txt', sizeBytes: 20, modifiedMs: 200 });
  const file10 = entry({ name: 'Archivo 10.txt', extension: 'txt', sizeBytes: 10, modifiedMs: 100 });

  it('keeps folders first regardless of direction', () => {
    const sortedAsc = sortEntries([file10, folder, file2], 'name', 'asc');
    expect(sortedAsc[0].name).toBe('Zetas');
    expect(sortedAsc[1].name).toBe('Archivo 2.txt');
    expect(sortedAsc[2].name).toBe('Archivo 10.txt');
    const sortedDesc = sortEntries([file10, folder, file2], 'name', 'desc');
    expect(sortedDesc[0].name).toBe('Zetas');
    expect(sortedDesc[1].name).toBe('Archivo 10.txt');
  });

  it('sorts by size and date', () => {
    expect(sortEntries([file2, file10], 'size', 'asc').map((e) => e.name)).toEqual([
      'Archivo 10.txt',
      'Archivo 2.txt'
    ]);
    expect(sortEntries([file2, file10], 'dateModified', 'desc')[0].name).toBe('Archivo 2.txt');
  });

  it('does not mutate the input', () => {
    const arr = [file2, file10];
    sortEntries(arr, 'name', 'asc');
    expect(arr.map((e) => e.name)).toEqual(['Archivo 2.txt', 'Archivo 10.txt']);
  });
});
