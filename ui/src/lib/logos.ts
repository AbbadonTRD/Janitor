import { managerOf } from './managers.ts';

// In the page itself: some 170 files at once would hold up the first key a person types.
const found = import.meta.glob<string>('../logos/*.webp', { eager: true, query: '?inline', import: 'default' });

export interface Logo {
  url: string;
  /** All black. It turns white on a dark ground. */
  ink: boolean;
}

/** By the name of the file. Where they come from is in `logos/README.md`. */
export const FILES: ReadonlyMap<string, Logo> = new Map(
  Object.entries(found).map(([path, url]) => {
    const file = path.slice(path.lastIndexOf('/') + 1, -'.webp'.length);
    return [file.replace(/\.ink$/, ''), { url, ink: file.endsWith('.ink') }];
  }),
);

export const fileOf = (id: string): string => id.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/-$/, '');

/** The language, the processor or the kind of installer. A beta often has a logo of its own. */
const BUILD = /(\.(ESR|MSIX|EXE|portable|x86|x64|arm64|[a-z]{2,3}(-[A-Za-z]{2,})?))+$/;
/** winget has them once per region or version. */
const SERIES: [start: string, as: string][] = [
  ['RiotGames.LeagueOfLegends.', 'RiotGames.LeagueOfLegends.EUW'],
  ['RiotGames.Valorant.', 'RiotGames.Valorant.EU'],
  ['Python.Python.', 'Python.Python.3.14'],
  ['EclipseAdoptium.Temurin.', 'EclipseAdoptium.Temurin.25.JDK'],
  ['OpenJS.NodeJS', 'OpenJS.NodeJS.LTS'],
  ['BlenderFoundation.Blender.LTS.', 'BlenderFoundation.Blender'],
  ['Canonical.Ubuntu.', 'Canonical.Ubuntu'],
  ['Adobe.Acrobat.Reader.', 'Adobe.Acrobat.Reader.64-bit'],
];

/** Some package managers are apps that have a logo already. */
const MANAGERS: Record<string, string> = { bun: 'Oven-sh.Bun', pip: 'Python.Python.3.14', uv: 'astral-sh.uv', cargo: 'Rustlang.Rustup', powershell: 'Microsoft.PowerShell', wsl: 'Canonical.Ubuntu' };
export const managerLogo = (key: string): Logo | null => FILES.get(fileOf(MANAGERS[key] ?? `manager.${key}`)) ?? null;

/** Null if Janitor does not know it for sure. A wrong logo is worse than a letter. */
export function logo(id: string): Logo | null {
  // Packages have none of their own, so they show where they come from.
  const manager = managerOf(id);
  if (manager) return managerLogo(manager);
  const as = SERIES.find(([start]) => id.startsWith(start))?.[1] ?? id;
  return FILES.get(fileOf(as)) ?? FILES.get(fileOf(as.replace(BUILD, ''))) ?? null;
}
