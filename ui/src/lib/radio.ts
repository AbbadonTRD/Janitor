const STEP: Record<string, number> = { ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 };

/** Arrow keys choose the neighbor in a row of options, as Windows does it. */
export function chooseByArrow(e: KeyboardEvent & { currentTarget: HTMLElement }): void {
  const step = STEP[e.key];
  if (step === undefined) return;
  const options = [...e.currentTarget.querySelectorAll<HTMLElement>('[role="radio"]')];
  const at = options.indexOf(document.activeElement as HTMLElement);
  const next = options[(at + step + options.length) % options.length];
  e.preventDefault();
  next?.focus();
  next?.click();
}
