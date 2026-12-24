/** Which rows a click is about. With Shift it reaches from the row clicked last. */
export class Picker {
  #from: string | null = null;
  #shift = false;

  /** A click on a label reaches its checkbox as a second click without the keys, so they are kept from before. */
  readonly keys = (e: MouseEvent | KeyboardEvent): void => void (this.#shift = e.shiftKey);

  reach(visible: string[], id: string): string[] {
    const [a, b] = [this.#from === null ? -1 : visible.indexOf(this.#from), visible.indexOf(id)];
    this.#from = id;
    return this.#shift && a >= 0 && b >= 0 ? visible.slice(Math.min(a, b), Math.max(a, b) + 1) : [id];
  }
}
