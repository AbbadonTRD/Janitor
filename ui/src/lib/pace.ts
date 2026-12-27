import type { Run, RunItem } from '../bridge/types.ts';
import { isPackage } from './removal.ts';

/** How far a run is, from 0 to 1. Up to `sure` it is known, the rest is an estimate, because some steps tell nothing. */
export interface Share {
  share: number;
  sure: number;
}

/** The part of a removal that belongs to the backup. */
const BACKUP = 0.25;
/** Where the steps of one app begin. Downloads are what takes long, and the only one with numbers. */
const LOADS = 0.05;
const INSTALLS = 0.65;
const CHECKS = 0.95;

const NOTHING: Share = { share: 0, sure: 0 };
const over = ({ state }: RunItem) => state !== 'waiting' && state !== 'running' && state !== 'stillThere';

export class Pace {
  #run = 0;
  #most: Share = NOTHING;
  #step = '';
  #since = 0;

  /** `now` in milliseconds. */
  look(run: Run, now: number): Share {
    if (run.id !== this.#run) [this.#run, this.#most, this.#step] = [run.id, NOTHING, ''];
    const step = `${run.phase} ${run.current} ${run.live?.step}`;
    if (step !== this.#step) [this.#step, this.#since] = [step, now];
    const { share, sure } = whole(run, (now - this.#since) / 1000);
    // A second try begins from the start again, what is on the screen does not.
    this.#most = { share: Math.max(this.#most.share, share), sure: Math.max(this.#most.sure, sure) };
    return this.#most;
  }
}

/** The part of the bar that belongs to what has its turn. Null if that is all of it, or nobody has one. */
export function turn(run: Run): { from: number; to: number } | null {
  const count = run.items.length;
  const saves = isPackage(run.kind) ? 0 : BACKUP;
  if (run.phase === 'backup') return { from: 0, to: saves };
  if (run.phase !== 'working' || run.current === null || (count === 1 && !saves)) return null;
  const at = (i: number) => saves + ((1 - saves) * i) / count;
  return { from: at(run.current), to: at(run.current + 1) };
}

/** Fast at first, then slower and slower. Never arrives, only the end of the step does that. */
const creep = (seconds: number, usual: number) => seconds / (seconds + usual);
const exactly = (share: number): Share => ({ share, sure: share });

function whole(run: Run, seconds: number): Share {
  const count = Math.max(1, run.items.length);
  const { live, phase, kind } = run;
  const known = live && live.totalKb > 0 ? Math.min(1, live.doneKb / live.totalKb) : null;
  if (phase === 'backup') return exactly((BACKUP * ((run.current ?? 0) + (known ?? 0))) / count);
  if (phase !== 'working') return NOTHING;
  const done = run.items.filter(over).length;
  const waits = run.current === null || run.items[run.current]?.note === 'busy';
  const one = waits ? NOTHING : isPackage(kind) && kind !== 'uninstall' ? app(live, known, seconds) : removal(live, known, seconds);
  const begin = isPackage(kind) ? 0 : BACKUP;
  const all = (part: number) => begin + (1 - begin) * Math.min(1, (done + part) / count);
  return { share: all(one.share), sure: all(one.sure) };
}

function app(live: Run['live'], known: number | null, seconds: number): Share {
  if (live?.step === 'downloading') {
    if (known !== null) return exactly(LOADS + (INSTALLS - LOADS) * known);
    return { share: LOADS + (INSTALLS - LOADS) * creep(seconds, 30), sure: LOADS };
  }
  // A large app usually takes longer, about a second for every ten megabytes.
  if (live?.step === 'installing') return { share: INSTALLS + (CHECKS - INSTALLS) * creep(seconds, Math.max(8, Math.max(live.totalKb, live.doneKb) / 1024 / 10)), sure: INSTALLS };
  return exactly(live?.step === 'checking' ? CHECKS : 0);
}

function removal(live: Run['live'], known: number | null, seconds: number): Share {
  // The folder can be empty while the uninstaller still tidies up.
  if (live?.step === 'removing' && known) return exactly(Math.min(CHECKS, known));
  return { share: 0.9 * creep(seconds, 12), sure: 0 };
}
