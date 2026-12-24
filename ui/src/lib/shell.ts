const WITH_CTRL = new Set(['r', 'p', 'f', 'g', 'j', 'u', 'o', 's', 'h', '+', '-', '=', '0']);
const ALONE = new Set(['F3', 'F5', 'F7', 'BrowserBack', 'BrowserForward', 'BrowserRefresh', 'BrowserSearch']);

const ofBrowser = (e: KeyboardEvent) =>
  ALONE.has(e.key) ||
  (e.ctrlKey && !e.altKey && WITH_CTRL.has(e.key.toLowerCase())) ||
  (e.altKey && !e.ctrlKey && (e.key === 'ArrowLeft' || e.key === 'ArrowRight'));

/** Menu, reload, print and zoom belong to a browser, not to an app. */
export function hideBrowser(): void {
  const stop = (e: Event) => e.preventDefault();
  addEventListener('contextmenu', stop);
  addEventListener('keydown', (e) => ofBrowser(e) && stop(e));
  addEventListener('wheel', (e) => e.ctrlKey && stop(e), { passive: false });
}
