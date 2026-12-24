import type { CatalogApp } from '../bridge/types.ts';
import type { Key } from '../texts/index.svelte.ts';

export const APP_GROUPS = ['browsers', 'communication', 'media', 'games', 'office', 'tools', 'code'] as const;
export const GROUP_TEXT: Record<(typeof APP_GROUPS)[number], Key> = {
  browsers: 'groupBrowsers',
  communication: 'groupCommunication',
  media: 'groupMedia',
  games: 'groupGames',
  office: 'groupOffice',
  tools: 'groupTools',
  code: 'groupCode',
};

/** Apps that go well together. */
export const SETS: { name: Key; ids: string[] }[] = [
  { name: 'setFresh', ids: ['Mozilla.Firefox', 'VideoLAN.VLC', '7zip.7zip', 'TheDocumentFoundation.LibreOffice', 'Bitwarden.Bitwarden'] },
  { name: 'setPlay', ids: ['Valve.Steam', 'EpicGames.EpicGamesLauncher', 'GOG.Galaxy', 'Discord.Discord', 'OBSProject.OBSStudio'] },
  { name: 'setCreate', ids: ['BlenderFoundation.Blender', 'GIMP.GIMP.3', 'Audacity.Audacity', 'OBSProject.OBSStudio'] },
  { name: 'setCode', ids: ['Git.Git', 'Microsoft.VisualStudioCode', 'OpenJS.NodeJS.LTS', 'Python.Python.3.14', 'Docker.DockerDesktop'] },
];

/** What runs, word for word as in `packages/src/run.rs`. */
export const command = ({ id, scope }: Pick<CatalogApp, 'id' | 'scope'>): string =>
  `winget install --id ${id} --exact --source winget --silent --disable-interactivity --accept-source-agreements --accept-package-agreements${scope === 'machine' ? ' --scope machine' : ''}`;

const plain = (s: string) => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

/** The picked apps that contain every word. Names come first. */
export function matching(apps: CatalogApp[], query: string, about: (id: string) => string | null): CatalogApp[] {
  const words = plain(query).split(/\s+/).filter(Boolean);
  const inName = (a: CatalogApp) => words.every((w) => plain(a.name).includes(w));
  const anywhere = (a: CatalogApp) => words.every((w) => plain(`${a.name} ${a.publisher ?? ''} ${a.id} ${about(a.id) ?? ''}`).includes(w));
  return [...apps.filter(inName), ...apps.filter((a) => !inName(a) && anywhere(a))];
}
