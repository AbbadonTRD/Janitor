import type { ReportInfo, Run, RunItem } from '../bridge/types.ts';
import { isOver } from './removal.ts';

/* A report is public. Whatever Janitor adds by itself names no program, no folder and no person. */

const PATH = /[a-z]:[\\/][^:*?"<>|\n]*/gi;
const MAIL = /[^\s@]+@[^\s@]+\.[^\s@]+/g;
const QUOTED = /"[^"]*"|“[^”]*”|«[^»]*»/g;

/** An error without anything that could be a name. */
export const quiet = (error: unknown): string =>
  String(error instanceof Error ? error.message : error)
    .replace(QUOTED, '“…”')
    .replace(PATH, 'C:\\…')
    .replace(MAIL, '…')
    .replace(/\s+/g, ' ')
    .trim()
    .slice(0, 200);

const KEPT = 5;
const failures: { time: string; what: string }[] = [];
const two = (n: number) => `${n}`.padStart(2, '0');

/** Keeps the last failures of the window for a report. */
export function remember(where: string, error: unknown, at = new Date()): void {
  const why = quiet(error);
  const what = `${where}: ${why}`;
  if (!why || failures.at(-1)?.what === what) return;
  failures.push({ time: `${two(at.getHours())}:${two(at.getMinutes())}`, what });
  if (failures.length > KEPT) failures.shift();
}
export const remembered = (): string[] => failures.map(({ time, what }) => `${time} ${what}`);

/** The same object, but every call that is refused is remembered. */
export const watched = <T extends object>(bridge: T): T =>
  Object.fromEntries(
    Object.entries(bridge).map(([name, call]) => [
      name,
      typeof call !== 'function'
        ? call
        : (...given: unknown[]) => {
            const answer = call(...given);
            if (answer instanceof Promise) answer.catch((e) => remember(name, e));
            return answer;
          },
    ]),
  ) as T;

/** Only these carry a number. The value of any other code can be a name. */
const NUMBERED = new Set(['exit', 'winget', 'start', 'open']);
function code(note: string): string {
  const [word = '', value = ''] = note.split(/:(.*)/s);
  if (!/^[a-z][a-z]*$/i.test(word)) return 'other';
  return NUMBERED.has(word) && /^[\da-f-]+$/i.test(value) ? `${word}:${value}` : word;
}

const MOST = 8;
function told({ kind, at, phase, items }: Run): string[] {
  const line = ({ removal, state, note }: RunItem, i: number) => `  ${i + 1} ${removal ? `${removal}: ` : ''}${state}${note ? `, ${code(note)}` : ''}`;
  return [
    `Last run: ${kind}, ${at.slice(0, 16).replace('T', ' ')}, ${phase}`,
    ...items.slice(0, MOST).map(line),
    ...(items.length > MOST ? [`  and ${items.length - MOST} more`] : []),
  ];
}

/** What goes along word for word. `view` says what the person was looking at. */
export function technical(info: ReportInfo | null, view: string, run: Run | null, failed: string[]): string {
  const block = (title: string, lines: string[]) => (lines.length ? [title, ...lines.map((l) => `  ${l}`)] : []);
  return [
    ...(info ? [`Janitor ${info.version}, ${info.installed ? '' : 'not '}installed`, info.windows, `WebView2 ${info.webview}`, ...(info.winget ? [`winget ${info.winget}`] : [])] : []),
    ...(view ? [view] : []),
    ...(info?.crash ? [`The last start broke: ${info.crash}`] : []),
    ...(run ? told(run) : []),
    ...block('Failures in the window:', failed),
    ...block('Helper, time in UTC:', info?.log ?? []),
  ].join('\n');
}

const TITLE = 80;
/** The first line, without its full stop. */
export function titleOf(text: string): string {
  const line = text.trim().split('\n')[0]!.trim().replace(/\.$/, '');
  if (line.length <= TITLE) return line;
  const cut = line.slice(0, TITLE + 1);
  return `${cut.slice(0, cut.lastIndexOf(' ') > 0 ? cut.lastIndexOf(' ') : TITLE)}…`;
}

/** The words of the person, and what follows them. When it gets too long, only their end may be cut. */
export const body = (text: string, picture: string | null, details: string | null): { text: string; rest: string } => ({
  text: `### What happened\n${text.trim()}`,
  rest: (picture ? `\n\n### Picture\n${picture}` : '') + (details ? `\n\n### Technical details\n\`\`\`\n${details.replaceAll('```', "'''")}\n\`\`\`\n` : ''),
});

/** Here Janitor did what it should: the person stopped it, or the PC was not ready. */
const EXPECTED = new Set(['cancelled', 'stopped', 'offline', 'driveMissing', 'installerBusy', 'restartFirst', 'goesOn', 'denied', 'itself', 'space', 'memory', 'notForThisPc', 'running', 'busy']);
const WRONG: Partial<Record<RunItem['state'], true>> = { failed: true, stillThere: true, notSaved: true };
/** Without the names of other programs that had its files open. Those are nobody else's business. */
export const unnamed = (note: string): string => note.replace(/^(installer|inUse):.*/s, '$1');
/** What is worth a report. */
export const problems = (run: Run): RunItem[] => (isOver(run) ? run.items.filter((i) => WRONG[i.state] && !EXPECTED.has(i.note?.split(':')[0] ?? '')) : []);

export interface Area {
  x: number;
  y: number;
  w: number;
  h: number;
}
export type Grip = 'new' | 'move' | 'n' | 'ne' | 'e' | 'se' | 's' | 'sw' | 'w' | 'nw';
interface Point {
  x: number;
  y: number;
}

const SMALLEST = 8;
const within = (v: number, least: number, most: number) => Math.min(Math.max(v, least), Math.max(least, most));

/** The frame after the pointer went from one point to another. */
export function frame(grip: Grip, was: Area, from: Point, to: Point, width: number, height: number): Area {
  const [dx, dy] = [to.x - from.x, to.y - from.y];
  if (grip === 'move') return { ...was, x: within(was.x + dx, 0, width - was.w), y: within(was.y + dy, 0, height - was.h) };
  if (grip === 'new') {
    const [x1, x2, y1, y2] = [within(from.x, 0, width), within(to.x, 0, width), within(from.y, 0, height), within(to.y, 0, height)];
    return { x: Math.min(x1, x2), y: Math.min(y1, y2), w: Math.abs(x2 - x1), h: Math.abs(y2 - y1) };
  }
  let [left, top, right, bottom] = [was.x, was.y, was.x + was.w, was.y + was.h];
  if (grip.includes('w')) left = within(left + dx, 0, right - SMALLEST);
  if (grip.includes('e')) right = within(right + dx, left + SMALLEST, width);
  if (grip.includes('n')) top = within(top + dy, 0, bottom - SMALLEST);
  if (grip.includes('s')) bottom = within(bottom + dy, top + SMALLEST, height);
  return { x: left, y: top, w: right - left, h: bottom - top };
}
/** Smaller than that was a click, not a frame. */
export const isFrame = ({ w, h }: Area): boolean => w >= SMALLEST && h >= SMALLEST;

/** Where a part of the window is in its picture, which has more points on a sharp screen. */
export function areaOf(box: { left: number; top: number; right: number; bottom: number }, page: number, width: number, height: number): Area {
  const scale = width / page;
  const [x, y] = [within(Math.round(box.left * scale), 0, width), within(Math.round(box.top * scale), 0, height)];
  return { x, y, w: within(Math.round(box.right * scale), 0, width) - x, h: within(Math.round(box.bottom * scale), 0, height) - y };
}
