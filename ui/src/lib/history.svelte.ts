import { bridge } from '../bridge/index.ts';
import type { Backup, Run, Stayed } from '../bridge/types.ts';
import { isOver } from './removal.ts';

/** A run, its backup, or both. The backup sometimes lives longer. */
export interface Past {
  id: number;
  at: string;
  run: Run | null;
  backup: Backup | null;
}

/** Newest first. */
export function pair(runs: Run[], backups: Backup[]): Past[] {
  const byId = new Map(backups.map((b) => [b.id, b]));
  const used = new Set(runs.map((r) => r.backup));
  const past = runs.map((run): Past => ({ id: run.id, at: run.at, run, backup: (run.backup === null ? null : byId.get(run.backup)) ?? null }));
  for (const backup of backups) if (!used.has(backup.id)) past.push({ id: backup.id, at: backup.at, run: null, backup });
  return past.sort((a, b) => b.at.localeCompare(a.at) || b.id - a.id);
}

/** What the app has done so far and what can be brought back. */
export class History {
  /** Null until the first answer. */
  list = $state.raw<Past[] | null>(null);
  failed = $state(false);
  #shown = $state<number | null>(null);
  /** The one the right column is about. */
  shown = $derived(this.list?.find((p) => p.id === this.#shown) ?? this.list?.[0] ?? null);
  /** Program whose settings are being put back. */
  restoring = $state<string | null>(null);
  deleting = $state(false);
  /** What did not come back, by program. */
  stayed = $state.raw<{ program: string; list: Stayed[] } | null>(null);
  /** What went wrong, by program or for the whole backup. */
  error = $state.raw<{ program: string | null; code: string } | null>(null);
  #newest = 0;

  show(id: number): void {
    this.error = this.stayed = null;
    this.#shown = id;
  }

  async load(): Promise<void> {
    const mine = ++this.#newest;
    this.failed = false;
    try {
      const [runs, backups] = await Promise.all([bridge.history(), bridge.backups()]);
      if (mine === this.#newest) this.list = pair(runs.filter(isOver), backups);
    } catch (e) {
      console.error(e);
      if (mine !== this.#newest) return;
      this.list = null;
      this.failed = true;
    }
  }

  async restore(backup: number, program: string): Promise<void> {
    if (this.restoring !== null || this.deleting) return;
    this.restoring = program;
    this.error = null;
    try {
      await bridge.restoreSettings(backup, program);
    } catch (e) {
      console.error(e);
      this.error = { program, code: String(e) };
    }
    await this.load();
    this.restoring = null;
  }

  /** Leftovers that were cleared away. */
  async bringBack(backup: number, program: string): Promise<void> {
    if (this.restoring !== null || this.deleting) return;
    this.restoring = program;
    this.error = this.stayed = null;
    try {
      const list = await bridge.restoreLeftovers(backup, program);
      if (list.length) this.stayed = { program, list };
    } catch (e) {
      console.error(e);
      this.stayed = { program, list: [{ path: '', note: String(e) }] };
    }
    await this.load();
    this.restoring = null;
  }

  async delete(backup: number): Promise<void> {
    if (this.restoring !== null || this.deleting) return;
    this.deleting = true;
    this.error = null;
    try {
      await bridge.deleteBackup(backup);
    } catch (e) {
      console.error(e);
      this.error = { program: null, code: String(e) };
    }
    await this.load();
    this.deleting = false;
  }
}
