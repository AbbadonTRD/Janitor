import { tick } from 'svelte';
import { bridge } from '../bridge/index.ts';
import type { ReportInfo, Run } from '../bridge/types.ts';
import { isOver } from './removal.ts';
import { areaOf, body, isFrame, remembered, titleOf, type Area } from './report.ts';

interface Picture {
  blob: Blob;
  url: string;
  width: number;
  height: number;
}

async function toPicture(blob: Blob): Promise<Picture> {
  const reader = new FileReader();
  const url = new Promise<string>((done, fail) => {
    reader.onload = () => done(reader.result as string);
    reader.onerror = () => fail(reader.error);
  });
  reader.readAsDataURL(blob);
  const { width, height } = await createImageBitmap(blob);
  return { blob, url: await url, width, height };
}

async function cut({ blob }: Picture, { x, y, w, h }: Area): Promise<Picture> {
  const canvas = Object.assign(document.createElement('canvas'), { width: Math.round(w), height: Math.round(h) });
  canvas.getContext('2d')!.drawImage(await createImageBitmap(blob), Math.round(x), Math.round(y), canvas.width, canvas.height, 0, 0, canvas.width, canvas.height);
  const part = await new Promise<Blob | null>((done) => canvas.toBlob(done, 'image/png'));
  if (!part) throw new Error('no picture');
  return toPicture(part);
}

/** Two frames later the page is drawn as it is now. */
const drawn = () => tick().then(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));

/** What the person is writing. It stays until it was sent. */
export class Report {
  text = $state('');
  /** The technical details go along. */
  details = $state(true);
  info = $state.raw<ReportInfo | null>(null);
  failures = $state.raw<string[]>([]);
  /** The run it is about, otherwise the last one. */
  run = $state.raw<Run | null>(null);
  /** The page before this one. */
  from = $state('programs');
  picture = $state.raw<Picture | null>(null);
  /** Just taken, still with everything on it. */
  whole = $state.raw<Picture | null>(null);
  area = $state.raw<Area>({ x: 0, y: 0, w: 0, h: 0 });
  /** The person goes to where the problem is. */
  aiming = $state(false);
  /** Nothing of the report may be in the picture. */
  taking = $state(false);
  busy = $state(false);
  opened = $state(false);
  /** The picture waits in the clipboard. */
  copied = $state(false);
  textCopied = $state(false);
  trouble = $state<'pictureFailed' | 'reportNotOpened' | 'notCopied' | null>(null);
  /** The last Janitor broke, and nobody has said anything about it yet. */
  crashed = $state(false);
  #about: Run | null = null;
  #loading: Promise<unknown> = Promise.resolve();

  load(): Promise<unknown> {
    this.failures = remembered();
    const info = bridge.reportInfo().then((info) => (this.info = info), console.error);
    const last = this.#about
      ? (this.run = this.#about)
      : bridge.history().then((runs) => (this.run = runs.filter(isOver).toSorted((a, b) => b.id - a.id)[0] ?? null), console.error);
    return (this.#loading = Promise.all([info, last]));
  }

  /** Something was written or changed, so what was opened before is old. */
  touch(): void {
    this.opened = this.textCopied = false;
    this.trouble = null;
  }

  /** Begins a report about something Janitor said itself. Their own words are never lost. */
  begin(text: string, run: Run | null = null): void {
    const own = this.text.trim();
    if (!own.includes(text)) this.text = own ? `${own}\n\n${text}` : text;
    this.#about = run;
    this.touch();
  }

  /** Takes a picture of the window, or only of a part of the page. */
  async take(part?: Element | null): Promise<void> {
    if (this.taking) return;
    this.taking = true;
    const box = part?.getBoundingClientRect();
    try {
      await drawn();
      const all = await toPicture(await bridge.capture());
      this.trouble = null;
      if (box) this.picture = await cut(all, areaOf(box, innerWidth, all.width, all.height));
      else {
        this.area = { x: 0, y: 0, w: all.width, h: all.height };
        this.whole = all;
      }
      this.opened = false;
    } catch (e) {
      console.error(e);
      // Nobody asked for the other one, so it is not missed either.
      if (!box) this.trouble = 'pictureFailed';
    } finally {
      this.taking = this.aiming = false;
    }
  }

  async use(part: boolean): Promise<void> {
    if (!this.whole) return;
    try {
      this.picture = part && isFrame(this.area) ? await cut(this.whole, this.area) : this.whole;
    } catch (e) {
      console.error(e);
      this.trouble = 'pictureFailed';
    }
    this.whole = null;
  }

  async copyPicture(): Promise<void> {
    if (!this.picture) return;
    try {
      await bridge.copyPicture(this.picture.blob);
      this.copied = true;
    } catch (e) {
      console.error(e);
      this.copied = false;
    }
  }
  async showPicture(): Promise<void> {
    if (this.picture) await bridge.showPicture(this.picture.blob).catch(console.error);
  }

  /** `details` and `hint` as they stand on the page when it opens. */
  async open(hint: string, details: () => string | null): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    this.textCopied = false;
    // Only while Janitor is in front may it copy.
    await this.copyPicture();
    await this.#loading;
    const { text, rest } = body(this.text, this.picture && hint, details());
    try {
      await bridge.openReport(titleOf(this.text), text, rest);
      this.opened = true;
      this.trouble = null;
    } catch (e) {
      console.error(e);
      this.trouble = 'reportNotOpened';
    }
    this.busy = false;
  }

  async copyText(details: string | null): Promise<void> {
    const { text, rest } = body(this.text, null, details);
    try {
      await bridge.copyText(text + rest);
      this.textCopied = true;
    } catch (e) {
      console.error(e);
      this.trouble = 'notCopied';
    }
  }

  /** It is on GitHub, or nobody wants it any more. */
  clear(): void {
    this.text = '';
    this.picture = this.whole = this.#about = null;
    this.details = true;
    this.copied = false;
    this.touch();
  }
}
