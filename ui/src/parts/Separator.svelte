<script lang="ts">
  import { drag } from '../lib/drag.ts';

  interface Props {
    class: string;
    label: string;
    value: number;
    limits?: readonly [number, number];
    /** Pixels per arrow key. */
    step: number;
    /** `last` is false while the pointer still holds the line. */
    move(dx: number, last: boolean): void;
    fit(): void;
  }
  let { class: name, label, value, limits, step, move, fit }: Props = $props();

  function key(e: KeyboardEvent) {
    const dx = { ArrowLeft: -step, ArrowRight: step }[e.key];
    if (dx !== undefined) move(dx, true);
    else if (e.key === 'Enter') fit();
    else return;
    e.preventDefault();
    e.stopPropagation();
  }

  let last = 0;
  const press = (e: PointerEvent) =>
    drag(e, (dx) => move((last = dx), false), (moved) => moved && move(last, true));
</script>

<!-- A separator that can be moved is a control, see the ARIA pattern "window splitter". -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class={name}
  role="separator"
  tabindex="0"
  aria-orientation="vertical"
  aria-label={label}
  aria-valuenow={Math.round(value)}
  aria-valuemin={limits?.[0]}
  aria-valuemax={limits?.[1]}
  onpointerdown={press}
  ondblclick={fit}
  onkeydown={key}
></div>
