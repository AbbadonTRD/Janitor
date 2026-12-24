import { expect, test } from 'vitest';
import rules from '../../../rules/apps.json';
import { MARKS } from './marks.ts';
import { APP_GROUPS, command, matching, SETS } from './market.ts';

const apps = rules.apps.map(({ id, name, group }) => ({ id, name, group: group as (typeof APP_GROUPS)[number], publisher: null, version: '1', installed: null, scope: 'unknown' as const, asksOnce: false }));

test('sets and marks only name apps that exist', () => {
  const ids = new Set(apps.map((a) => a.id));
  for (const id of [...SETS.flatMap((s) => s.ids), ...Object.keys(MARKS)]) expect(ids.has(id), id).toBe(true);
  for (const app of apps) expect(APP_GROUPS).toContain(app.group);
});

test('a search finds names before descriptions', () => {
  const about = (id: string) => (id === 'Zen-Team.Zen-Browser' ? 'Built on Firefox' : null);
  expect(matching(apps, 'firefox', about).map((a) => a.name)).toEqual(['Firefox', 'Zen Browser']);
  expect(matching(apps, 'FIRE fox', about)[0]?.name).toBe('Firefox');
  expect(matching(apps, 'nothing like it', about)).toEqual([]);
});

test('the shown command is the one that runs', () => {
  const line = 'winget install --id Git.Git --exact --source winget --silent --disable-interactivity --accept-source-agreements --accept-package-agreements';
  expect(command({ id: 'Git.Git', scope: 'unknown' })).toBe(line);
  expect(command({ id: 'Git.Git', scope: 'machine' })).toBe(`${line} --scope machine`);
});
