import type { Reading } from '../bridge/types.ts';

/** Shorter readings are not worth a word. */
const WORTH = 400;
/** A stage stays at least this long, otherwise its text only flickers. */
const CALM = 300;

/** Turns the fast steps of Rust into something a person can read. */
export class Progress {
  shown = $state.raw<Reading | null>(null);
  /** When the list was last brought up to date. */
  finished = $state<number | null>(null);
  #latest: Reading | null = null;
  #changed = 0;
  #timer = 0;

  hear(reading: Reading): void {
    if (reading.stage === 'done') {
      clearTimeout(this.#timer);
      this.#timer = 0;
      this.#latest = this.shown = null;
      this.finished = Date.now();
      return;
    }
    this.#latest = reading;
    if (this.shown?.stage === reading.stage) this.shown = reading;
    else if (!this.#timer) {
      const wait = this.shown ? this.#changed + CALM - Date.now() : WORTH - reading.milliseconds;
      if (wait <= 0) this.#show();
      else this.#timer = setTimeout(() => this.#show(), wait) as unknown as number;
    }
  }

  #show(): void {
    this.#timer = 0;
    this.#changed = Date.now();
    this.shown = this.#latest;
  }
}
