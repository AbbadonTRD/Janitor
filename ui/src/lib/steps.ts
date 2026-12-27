import type { ComponentProps } from 'svelte';
import type Steps from '../parts/Steps.svelte';
import type { Along } from './bundle.ts';
import { t } from '../texts/index.svelte.ts';
import { join } from './format.ts';
import { managerOf, nameOf } from './managers.ts';
import { isSkill, onGithub } from './market.ts';
import type { Offer } from './places.ts';

type Step = ComponentProps<typeof Steps>['steps'][number];

/** Whoever wants to can upload something there. */
const OPEN = ['npm', 'pnpm', 'bun', 'pip', 'uv', 'dotnet', 'cargo', 'powershell', 'snap'];

/** What somebody should know before installing these. `along` comes first, and `turns` are package managers to switch on. */
export function installSteps(chosen: Offer[], along: Along[] = [], turns: string[] = []): Step[] {
  const from = new Set(chosen.flatMap((c) => managerOf(c.id) ?? []));
  /** winget runs the installers of the Store as well, and Chocolatey needs admin rights. All others write into a folder of the person. */
  const mayAsk = chosen.filter((c) => !c.extra && (!managerOf(c.id) || c.asksOnce || managerOf(c.id) === 'store')).length + along.filter((a) => a.asks).length;
  /** Through the helper: then it is known for sure. */
  const once = chosen.filter((c) => c.asksOnce).length;
  const skills = chosen.filter(isSkill);
  const direct = chosen.filter((c) => c.extra && !isSkill(c));
  const fromGithub = direct.filter(onGithub);
  const signed = direct.filter((c) => !onGithub(c));
  const names = (some: Offer[]) => join(some.map((c) => c.name));
  return [
    ...along.map(({ name }): Step => ({ glyph: 'install', title: t('managerAlong', { x: name }), text: t('managerAlongText') })),
    ...(turns.length ? [{ glyph: 'done' as const, title: t('listTurns', { L: join(turns.map(nameOf)) }), text: t('listTurnsText') }] : []),
    ...(once
      ? [{ glyph: 'ask' as const, title: t('asksOnce'), text: t(once === mayAsk ? 'asksOnceText' : 'asksOnceSome'), yours: true }]
      : mayAsk
        ? [{ glyph: 'ask' as const, title: t('mayAskTitle'), text: t(mayAsk > 1 ? 'mayAskEach' : 'mayAskOnce'), yours: true }]
        : []),
    ...direct.filter((c) => c.extra?.window).map(({ name }): Step => ({ glyph: 'window', title: t('ownInstaller', { x: name }), text: t('ownInstallerText'), yours: true })),
    ...(fromGithub.length ? [{ glyph: 'install' as const, title: t('fromGithub', { L: names(fromGithub) }), text: t('fromGithubText') }] : []),
    ...(signed.length ? [{ glyph: 'install' as const, title: t('fromMaker', { L: names(signed) }), text: t('fromMakerText') }] : []),
    ...(skills.length ? [{ glyph: 'ask' as const, title: t('skillRuns'), text: t('skillRunsText') }] : []),
    ...(from.has('choco') ? [{ glyph: 'report' as const, title: t('chocoScripts'), text: t('chocoScriptsText') }] : []),
    ...(from.has('scoop') ? [{ glyph: 'install' as const, title: t('scoopShelf'), text: t('scoopShelfText') }] : []),
    ...(OPEN.some((key) => from.has(key)) ? [{ glyph: 'report' as const, title: t('openShelf'), text: t('openShelfText') }] : []),
    ...(from.has('cargo') ? [{ glyph: 'update' as const, title: t('buildsHere'), text: t('buildsHereText') }] : []),
  ];
}
