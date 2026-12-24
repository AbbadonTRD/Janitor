import type { MenuItem } from './menu.ts';
import { app } from './state.svelte.ts';

interface Rows {
  /** What the person can do with the row. */
  items(id: string): MenuItem[];
  label(id: string): string;
  /** Ctrl and the right button take a row in or out without a menu. */
  toggle(id: string): void;
}

/** The right button and the menu key on a list whose rows carry `data-id`. */
export function rowMenu({ items, label, toggle }: Rows) {
  type On<E> = E & { currentTarget: HTMLElement };
  const rowOf = (e: Event) => (e.target as Element).closest<HTMLElement>('[data-id]');
  function open(list: HTMLElement, id: string, x: number, y: number, keys: boolean) {
    const from = () => {
      const row = list.querySelector<HTMLElement>(`[data-id="${CSS.escape(id)}"]`);
      return row?.matches('button') ? row : (row?.querySelector<HTMLElement>('input, button') ?? null);
    };
    app.menu = { label: label(id), items: () => items(id), x, y, from, keys };
  }
  return {
    oncontextmenu(e: On<MouseEvent>): void {
      const row = rowOf(e);
      if (!row) return;
      if (e.ctrlKey) toggle(row.dataset.id!);
      else open(e.currentTarget, row.dataset.id!, e.clientX, e.clientY, false);
    },
    onkeydown(e: On<KeyboardEvent>): void {
      const row = rowOf(e);
      if (!row || !(e.key === 'ContextMenu' || (e.key === 'F10' && e.shiftKey))) return;
      e.preventDefault();
      const { left, bottom } = (row.querySelector('input') ?? row).getBoundingClientRect();
      open(e.currentTarget, row.dataset.id!, left, bottom + 4, true);
    },
  };
}
