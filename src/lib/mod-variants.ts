import type { Mod } from './types';
import { metadataFields } from './library';

export function variantKey(mod: Mod): string | null {
 if (mod.archive || mod.legacy || !mod.project) return null;
 return mod.project.replace(/[A-Z]/g, letter => letter.toLowerCase());
}

export function collectVariants(mods: Mod[]): Map<string, Mod[]> {
 const groups = new Map<string, Mod[]>();
 for (const mod of mods) {
  const key = variantKey(mod);
  if (key === null) continue;
  const group = groups.get(key);
  if (group) group.push(mod);
  else groups.set(key, [mod]);
 }
 return groups;
}

export function displayVariants(sorted: Mod[], selected = '', preferred: ReadonlyMap<string, string> = new Map()): Mod[] {
 const groups = collectVariants(sorted);
 const seen = new Set<string>();
 return sorted.flatMap(mod => {
  const key = variantKey(mod);
  if (key === null) return [mod];
  if (seen.has(key)) return [];
  seen.add(key);
  const copies = groups.get(key)!;
  const choice = copies.find(copy => copy.id === selected)
   ?? copies.find(copy => copy.id === preferred.get(key))
   ?? copies.find(copy => copy.enabled)
   ?? copies[0];
  return [choice];
 });
}

export function libraryDate(timestamp: number | undefined): Date | null {
 if (!timestamp || timestamp < 0) return null;
 const value = new Date(timestamp);
 return Number.isFinite(value.getTime()) ? value : null;
}

export function publishedDate(mod: Mod): Date | null {
 const fields = new Map(metadataFields(mod.metadata).map(field => [field.key, field.value]));
 const nexus = fields.get('nexus.json.Download.file.uploaded_timestamp');
 if (nexus && /^\d+$/.test(nexus)) return libraryDate(Number(nexus) * 1000);
 for (const key of ['nexus.json.Download.file.uploaded_time','curseforge.json.Download.file.fileDate','Game library.Installed file.fileDate']) {
  const value = fields.get(key);
  const date = value ? libraryDate(Date.parse(value)) : null;
  if (date) return date;
 }
 return null;
}
