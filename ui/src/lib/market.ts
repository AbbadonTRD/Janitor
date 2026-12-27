import { APP_GROUPS, type AppGroup, type CatalogApp } from '../bridge/types.ts';
import type { Key } from '../texts/index.svelte.ts';

export { APP_GROUPS };
export const GROUP_TEXT: Record<AppGroup, Key> = {
  browsers: 'groupBrowsers',
  communication: 'groupCommunication',
  media: 'groupMedia',
  design: 'groupDesign',
  games: 'groupGames',
  office: 'groupOffice',
  ai: 'groupAi',
  code: 'groupCode',
  network: 'groupNetwork',
  tools: 'groupTools',
  skills: 'groupSkills',
};

/** The groups with a page of their own. The skills stand under Developer's Choice. */
export const SHELVES = APP_GROUPS.filter((g) => g !== 'skills');

/** Developer's Choice: picked by the maker of Janitor. The skills follow as one collection. */
export const CHOICE = ['ZedIndustries.Zed', 'Anthropic.Claude', 'Anthropic.ClaudeCode', 'web:raylight.app', 'github:Davidonchik/rustify', 'github:isaac-btw/AmericasLauncher'];

/** So many of a group next to the others. Fills one, two, three and four columns without a gap. */
export const FIRST = 12;

/** Apps that go well together. Six of them, so that no row has a gap. */
export const SETS: { name: Key; ids: string[] }[] = [
  { name: 'setFresh', ids: ['Mozilla.Firefox', 'VideoLAN.VLC', '7zip.7zip', 'TheDocumentFoundation.LibreOffice', 'Bitwarden.Bitwarden'] },
  { name: 'setPlay', ids: ['Valve.Steam', 'EpicGames.EpicGamesLauncher', 'GOG.Galaxy', 'Discord.Discord', 'OBSProject.OBSStudio'] },
  { name: 'setCreate', ids: ['Canva.Canva', 'Canva.Affinity', 'BlenderFoundation.Blender', 'GIMP.GIMP.3', 'Audacity.Audacity'] },
  { name: 'setCode', ids: ['Git.Git', 'Microsoft.VisualStudioCode', 'OpenJS.NodeJS.LTS', 'Python.Python.3.14', 'Docker.DockerDesktop'] },
  { name: 'setAi', ids: ['Anthropic.ClaudeCode', 'OpenAI.Codex', 'Anysphere.Cursor', 'Anomaly.OpenCode', 'T3Tools.T3Code'] },
  { name: 'setNetwork', ids: ['WiresharkFoundation.Wireshark', 'PuTTY.PuTTY', 'WinSCP.WinSCP', 'Insecure.Nmap', 'Postman.Postman'] },
];

/** Its page is on GitHub. The others have one of their own. */
export const onGithub = (a: Pick<CatalogApp, 'extra'>): boolean => a.extra?.page.startsWith('https://github.com/') ?? false;

/** Whether a click can choose it. Of some that do not come from winget only the page is left. */
export const free = (a: CatalogApp): boolean => a.installed === null && a.extra?.can !== false;

export const isSkill = (a: Pick<CatalogApp, 'group'>): boolean => a.group === 'skills';

/** Skills that Janitor can install by itself, also if this PC still lacks what they need. Some have a setup of their own. */
export const installable = (skills: CatalogApp[]): CatalogApp[] => skills.filter((a) => a.installed !== null || a.extra?.commands.length);

/** What runs, word for word as in `packages/src/run.rs` and `extras.rs`. Only with quotes where PowerShell needs them. */
export const command = ({ id, scope, extra }: Pick<CatalogApp, 'id' | 'scope' | 'extra'>): string =>
  extra?.commands.join('\n') ??
  `winget install --id ${/[^\w.+-]/.test(id) ? `"${id}"` : id} --exact --source winget --silent --disable-interactivity --accept-source-agreements --accept-package-agreements${scope === 'machine' ? ' --scope machine' : ''}`;

const plain = (s: string) => s.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

/** The picked apps that fit every word. Names that begin with it come first, then names that contain it. */
export function matching(apps: CatalogApp[], query: string, about: (id: string) => string | null): CatalogApp[] {
  const words = plain(query).split(/\s+/).filter(Boolean);
  const begins = (text: string) => words.every((w) => plain(text).split(/[^\p{L}\p{N}+#]+/u).some((part) => part.startsWith(w)));
  const rank = (a: CatalogApp) => {
    if (begins(a.name)) return 0;
    if (words.every((w) => plain(a.name).includes(w))) return 1;
    return begins(`${a.name} ${a.publisher ?? ''} ${a.id} ${about(a.id) ?? ''}`) ? 2 : 3;
  };
  const ranked = apps.map((app) => ({ app, rank: rank(app) }));
  return [0, 1, 2].flatMap((r) => ranked.filter((x) => x.rank === r).map((x) => x.app));
}
