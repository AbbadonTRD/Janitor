import { describe, expect, test } from 'vitest';
import { runItem, sampleRun } from '../../tests/samples.ts';
import type { ReportInfo } from '../bridge/types.ts';
import { areaOf, body, frame, problems, quiet, remember, remembered, technical, titleOf, watched } from './report.ts';

const info: ReportInfo = { version: '0.3.0', windows: 'Windows 11 25H2 (26300.1)', webview: '143.0', winget: 'v1.30.320', installed: true, log: ['19:56:44 Remove: started'], crash: null, sends: false };

describe('what may be read by anyone', () => {
  test('folders, addresses and quoted names stay out', () => {
    expect(quiet('C:\\Program Files\\KeePassXC\\x.exe: Access denied (os error 5)')).toBe('C:\\…: Access denied (os error 5)');
    expect(quiet('open "Razer Central" or “Notes” for anna.b@example.org')).toBe('open “…” or “…” for …');
    expect(quiet(new Error("Cannot read properties of null (reading 'id')"))).toBe("Cannot read properties of null (reading 'id')");
    expect(quiet('a\n  b')).toBe('a b');
    expect(quiet('x'.repeat(900)).length).toBeLessThanOrEqual(200);
  });

  test('the last five failures are kept, the same one only once', () => {
    const at = new Date(2026, 11, 24, 21, 4);
    for (const why of ['a', 'b', 'b', 'c', 'd', 'e', 'f']) remember('updates', why, at);
    remember('updates', '', at);
    expect(remembered()).toEqual(['b', 'c', 'd', 'e', 'f'].map((why) => `21:04 updates: ${why}`));
  });

  test('a run is told without the names of its programs', () => {
    const run = sampleRun({
      phase: 'done',
      items: [runItem('Razer Central', { state: 'failed', note: 'exit:1603' }), runItem('Notes', { state: 'failed', note: 'running:Notes' }), runItem('Alpha', { state: 'failed', note: 'winget:8A150011', removal: null }), runItem('Beta', { state: 'done' })],
    });
    const text = technical(info, 'page programs', run, ['21:04 updates: x']);
    expect(text).toBe(
      `Janitor 0.3.0, installed
Windows 11 25H2 (26300.1)
WebView2 143.0
winget v1.30.320
page programs
Last run: remove, 2026-12-23 10:00, done
  1 ownWindow: failed, exit:1603
  2 ownWindow: failed, running
  3 failed, winget:8A150011
  4 ownWindow: done
Failures in the window:
  21:04 updates: x
Helper, time in UTC:
  19:56:44 Remove: started`,
    );
    expect(text).not.toMatch(/Razer|Notes|Alpha|Beta/);
  });

  test('a long run is cut, and what is missing is left out', () => {
    const run = sampleRun({ phase: 'done', items: Array.from({ length: 30 }, (_, i) => runItem(`P${i}`, { state: 'done' })) });
    expect(technical(info, '', run, [])).toContain('  8 ownWindow: done\n  and 22 more\nHelper');
    expect(technical({ ...info, winget: null, installed: false, log: [], crash: '0.3.0 app/src/x.rs:7: oh' }, '', null, [])).toBe('Janitor 0.3.0, not installed\nWindows 11 25H2 (26300.1)\nWebView2 143.0\nThe last start broke: 0.3.0 app/src/x.rs:7: oh');
    expect(technical(null, 'page x', null, [])).toBe('page x');
  });
});

test('the report has the words of the person first and the details last', () => {
  expect(body(' It broke. ', null, null)).toEqual({ text: '### What happened\nIt broke.', rest: '' });
  expect(body('It broke.', 'Press Ctrl+V.', 'a\n```\nb')).toEqual({ text: '### What happened\nIt broke.', rest: "\n\n### Picture\nPress Ctrl+V.\n\n### Technical details\n```\na\n'''\nb\n```\n" });
});

test('only what Janitor may have done wrong is worth a report', () => {
  const run = sampleRun({
    phase: 'done',
    items: [runItem('A', { state: 'failed', note: 'exit:1' }), runItem('B', { state: 'failed', note: 'cancelled' }), runItem('C', { state: 'skipped', note: 'stopped' }), runItem('D', { state: 'done' }), runItem('E', { state: 'stillThere' }), runItem('F', { state: 'notSaved' }), runItem('G', { state: 'failed', note: 'offline' }), runItem('H', { state: 'failed', note: 'installer:Riot Client' })],
  });
  expect(problems(run).map((i) => i.name)).toEqual(['A', 'E', 'F', 'H']);
  expect(problems(sampleRun({ phase: 'working', items: run.items }))).toEqual([]);
});

describe('the part of the picture', () => {
  const was = { x: 100, y: 100, w: 200, h: 100 };
  const at = (x: number, y: number) => ({ x, y });

  test('a new frame can be drawn in any direction and ends at the picture', () => {
    expect(frame('new', was, at(300, 200), at(250, 120), 800, 600)).toEqual({ x: 250, y: 120, w: 50, h: 80 });
    expect(frame('new', was, at(700, 500), at(900, 700), 800, 600)).toEqual({ x: 700, y: 500, w: 100, h: 100 });
  });
  test('moving keeps its size and stays in the picture', () => {
    expect(frame('move', was, at(150, 150), at(170, 140), 800, 600)).toEqual({ x: 120, y: 90, w: 200, h: 100 });
    expect(frame('move', was, at(150, 150), at(-900, 9000), 800, 600)).toEqual({ x: 0, y: 500, w: 200, h: 100 });
  });
  test('a corner changes two sides, an edge one, and nothing turns over', () => {
    expect(frame('se', was, at(300, 200), at(350, 260), 800, 600)).toEqual({ x: 100, y: 100, w: 250, h: 160 });
    expect(frame('nw', was, at(100, 100), at(80, 90), 800, 600)).toEqual({ x: 80, y: 90, w: 220, h: 110 });
    expect(frame('w', was, at(100, 150), at(900, 150), 800, 600)).toEqual({ x: 292, y: 100, w: 8, h: 100 });
    expect(frame('n', was, at(150, 100), at(150, -50), 800, 600)).toEqual({ x: 100, y: 0, w: 200, h: 200 });
  });
  test('a place in the window becomes a part of the picture', () => {
    // 125 percent: the picture has more points than the page.
    expect(areaOf({ left: 800, top: 40, right: 1240, bottom: 780 }, 1240, 1550, 975)).toEqual({ x: 1000, y: 50, w: 550, h: 925 });
    expect(areaOf({ left: -10, top: 0, right: 2000, bottom: 9000 }, 1240, 1550, 975)).toEqual({ x: 0, y: 0, w: 1550, h: 975 });
  });
});

test('the title is the first thing the person wrote', () => {
  expect(titleOf('\n  Update hangs.  \nIt never ends.')).toBe('Update hangs');
  expect(titleOf('')).toBe('');
  expect(titleOf('one two '.repeat(30))).toMatch(/^(one two )+one…$|^(one two )*one two…$/);
  expect(titleOf('one two '.repeat(30)).length).toBeLessThanOrEqual(81);
  expect(titleOf('x'.repeat(200))).toBe(`${'x'.repeat(80)}…`);
});

test('a refused call is remembered and still refused', async () => {
  const bridge = watched({ clean: () => Promise.reject('busy in "Notes"'), icon: (id: string) => id, window: { close: 1 } });
  await expect(bridge.clean()).rejects.toBe('busy in "Notes"');
  expect(remembered().at(-1)).toMatch(/^\d\d:\d\d clean: busy in “…”$/);
  expect(bridge.icon('a')).toBe('a');
  expect(bridge.window.close).toBe(1);
});
