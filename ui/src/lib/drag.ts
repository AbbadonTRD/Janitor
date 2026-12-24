/** Follows the pointer until it lets go. `end` says whether it ever moved. */
export function drag(e: PointerEvent, move: (dx: number) => void, end: (moved: boolean) => void): void {
  if (e.button !== 0) return;
  const handle = e.currentTarget as HTMLElement;
  const from = e.clientX;
  let moved = false;
  const follow = ({ clientX }: PointerEvent) => {
    if (clientX === from && !moved) return;
    moved = true;
    move(clientX - from);
  };
  handle.setPointerCapture(e.pointerId);
  handle.classList.add('dragging');
  document.body.classList.add('dragging-x');
  handle.addEventListener('pointermove', follow);
  handle.addEventListener(
    'lostpointercapture',
    () => {
      handle.removeEventListener('pointermove', follow);
      handle.classList.remove('dragging');
      document.body.classList.remove('dragging-x');
      end(moved);
    },
    { once: true },
  );
}
