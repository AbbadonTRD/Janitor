import { bridge } from '../bridge/index.ts';
import type { Device } from '../bridge/types.ts';
import { isUnsure } from './devices.ts';

/** Drivers of the most important devices. Asking the vendors takes half a minute and holds nothing up. */
export class Devices {
  /** Null until the first answer. */
  list = $state.raw<Device[] | null>(null);
  /** Not even the installed ones could be read. */
  failed = $state(false);
  checking = $state(false);
  checkFailed = $state(false);
  #shown = $state<string | null>(null);
  /** The one the right column is about. Something new comes first. */
  shown = $derived(this.list?.find((d) => d.id === this.#shown) ?? this.list?.find((d) => d.state === 'new') ?? this.list?.[0] ?? null);
  /** What could not be opened. */
  notOpened = $state<Device['opens'] | null>(null);

  fresh = $derived((this.list ?? []).filter((d) => d.state === 'new').length);
  unsure = $derived((this.list ?? []).filter(isUnsure).length);
  /** The last time somebody was asked. */
  checkedAt = $derived((this.list ?? []).reduce<string | null>((last, { checked }) => (checked !== null && (last === null || checked > last) ? checked : last), null));

  pick(id: string): void {
    this.#shown = id;
    this.notOpened = null;
  }

  /** First what is known, then the question to the vendors. An answer of today is enough for them. */
  async open(): Promise<void> {
    if (this.checking) return;
    this.failed = false;
    try {
      this.list = await bridge.devices();
    } catch (e) {
      console.error(e);
      this.failed = this.list === null;
      return;
    }
    await this.check(false);
  }

  async check(again: boolean): Promise<void> {
    if (this.checking) return;
    this.checking = true;
    this.checkFailed = false;
    try {
      this.list = await bridge.checkDevices(again);
    } catch (e) {
      console.error(e);
      this.checkFailed = true;
    } finally {
      this.checking = false;
    }
  }

  async show(opens: Device['opens']): Promise<void> {
    this.notOpened = null;
    await bridge.openDevice(opens).catch((e) => {
      console.error(e);
      this.notOpened = opens;
    });
  }
}
