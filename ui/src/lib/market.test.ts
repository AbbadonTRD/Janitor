import { expect, test } from 'vitest';
import rules from '../../../rules/apps.json';
import extras from '../../../rules/extras.json';
import { APP_GROUPS, CHOICE, command, free, matching, SETS } from './market.ts';

const apps = rules.apps.map(({ id, name, group }) => ({ id, name, group: group as (typeof APP_GROUPS)[number], publisher: null, version: '1', installed: null, scope: 'unknown' as const, asksOnce: false, extra: null, program: null }));

test('sets only name apps that exist', () => {
  const ids = new Set(apps.map((a) => a.id));
  for (const id of SETS.flatMap((s) => s.ids)) expect(ids.has(id), id).toBe(true);
  for (const app of apps) expect(APP_GROUPS).toContain(app.group);
});

test("Developer's Choice only names what the page has", () => {
  const ids = [...rules.apps, ...extras.extras].map((a) => a.id);
  for (const id of CHOICE) expect(ids).toContain(id);
  // Six fill one, two and three columns without a gap.
  expect(CHOICE).toHaveLength(6);
  expect(CHOICE).toContain('web:raylight.app');
});

test('the skills are the ones that were picked', () => {
  const skills = extras.extras.filter((e) => e.group === 'skills').map((e) => e.name);
  expect(skills).toHaveLength(15);
  expect(skills.slice(0, 7)).toEqual(['Superpowers', 'GSD Core', 'Taste Skill', 'I have ADHD', 'Elephant Goldfish Model', 'Security Audit', 'Emil Kowalski Motion']);
  for (const kept of ['Document Skills', 'Understand Anything', 'Context7']) expect(skills).toContain(kept);
  for (const gone of ['Caveman', 'Last 30 Days', 'gstack', 'Skills for Real Engineers']) expect(skills).not.toContain(gone);
});

test('what GitHub offers is only a choice if this PC can do it', () => {
  const extra = { page: 'https://github.com/a/b', can: true, needs: [], window: false, commands: ['one', 'two'] };
  expect(free({ ...apps[0]!, extra })).toBe(true);
  expect(free({ ...apps[0]!, extra: { ...extra, can: false } })).toBe(false);
  expect(free({ ...apps[0]!, installed: '' })).toBe(false);
  expect(command({ id: 'skill:x', scope: 'user', extra })).toBe('one\ntwo');
});

test('a search finds names before descriptions', () => {
  const about = (id: string) => (id === 'Zen-Team.Zen-Browser' ? 'Built on Firefox' : null);
  expect(matching(apps, 'firefox', about).map((a) => a.name)).toEqual(['Firefox', 'Zen Browser']);
  expect(matching(apps, 'FIRE fox', about)[0]?.name).toBe('Firefox');
  // Not PrusaSlicer first, and nobody means a maker by letters from the middle of his name.
  expect(matching(apps, 'rus', about).map((a) => a.name)).toEqual(['Rust', 'PrusaSlicer']);
  expect(matching(apps, '7-zip', about)[0]?.name).toBe('7-Zip');
  expect(matching(apps, 'c++', () => null)).toEqual([]);
  expect(matching(apps, 'nothing like it', about)).toEqual([]);
});

test('the shown command is the one that runs', () => {
  // Somebody may copy it, and in PowerShell a few signs in names would mean something else.
  expect(command({ id: 'Allen&Heath.SQMixPad', scope: 'unknown', extra: null })).toContain('--id "Allen&Heath.SQMixPad" --exact');
  const line = 'winget install --id Git.Git --exact --source winget --silent --disable-interactivity --accept-source-agreements --accept-package-agreements';
  expect(command({ id: 'Git.Git', scope: 'unknown', extra: null })).toBe(line);
  expect(command({ id: 'Git.Git', scope: 'machine', extra: null })).toBe(`${line} --scope machine`);
});
