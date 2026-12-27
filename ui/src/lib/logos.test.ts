import { expect, test } from 'vitest';
import rules from '../../../rules/apps.json';
import extras from '../../../rules/extras.json';
import { fileOf, FILES, logo, managerLogo } from './logos.ts';
import { ROWS } from './managers.ts';

const picked = [...rules.apps, ...extras.extras].map((a) => a.id);

test('everything picked has its own logo, and no file is left over', () => {
  expect(picked.filter((id) => !logo(id))).toEqual([]);
  expect(new Set(picked.map(fileOf)).size).toBe(picked.length);
  const own = [...FILES.keys()].filter((file) => file.startsWith('manager-')).map((file) => file.slice('manager-'.length));
  expect([...FILES.keys()].filter((file) => !file.startsWith('manager-')).sort()).toEqual(picked.map(fileOf).sort());
  expect(own.filter((key) => !ROWS.some((r) => r.key === key))).toEqual([]);
});

test('a package looks like its manager', () => {
  expect(ROWS.filter(({ key }) => !managerLogo(key))).toEqual([]);
  expect(logo('npm:cowsay')).toEqual(managerLogo('npm'));
  expect([logo('pnpm:cowsay')?.url === logo('npm:cowsay')?.url, logo('ps7:Pester')]).toEqual([false, logo('Microsoft.PowerShell')]);
  expect(logo('uv:ruff')).toEqual(logo('astral-sh.uv'));
  expect(logo('wsl:Ubuntu')).toEqual(logo('Canonical.Ubuntu'));
});

test('another language or build of an app looks the same, another product does not', () => {
  const same = (id: string, as: string) => expect(logo(id), id).toEqual(logo(as));
  same('Mozilla.Firefox.de', 'Mozilla.Firefox');
  same('Mozilla.Firefox.ca-valencia', 'Mozilla.Firefox');
  same('Mozilla.Thunderbird.ESR.pt-BR', 'Mozilla.Thunderbird');
  same('Postman.Postman.arm64', 'Postman.Postman');
  same('RiotGames.LeagueOfLegends.NA', 'RiotGames.LeagueOfLegends.EUW');
  same('Python.Python.3.12', 'Python.Python.3.14');
  same('EclipseAdoptium.Temurin.21.JRE', 'EclipseAdoptium.Temurin.25.JDK');
  same('OpenJS.NodeJS.22', 'OpenJS.NodeJS.LTS');
  same('BlenderFoundation.Blender.LTS.4.5', 'BlenderFoundation.Blender');
  for (const id of ['Discord.Discord.Canary', 'Microsoft.Office.2010.FilterPacks', 'Foo.Firefox', 'Mozilla', 'constructor', '']) expect(logo(id), id).toBeNull();
});
