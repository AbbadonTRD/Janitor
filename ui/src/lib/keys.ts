const MOVES = ['Tab', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'Home', 'End', 'PageUp', 'PageDown'];

/** Notes at the page whether somebody moves with the keyboard. Only then the focus gets a ring. */
export function watchKeys(root = document.documentElement): void {
  addEventListener('keydown', (e) => MOVES.includes(e.key) && root.toggleAttribute('data-keys', true), true);
  addEventListener('pointerdown', () => root.removeAttribute('data-keys'), true);
}
