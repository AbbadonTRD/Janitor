<script lang="ts">
  import { backOut, cubicIn } from 'svelte/easing';

  let { text }: { text: string } = $props();

  const LATER = 55;
  const UP = 300;
  const DOWN = 520;

  /** Every word is a cube, one after the other: the old side leaves over the top, the new one comes up from below. */
  function turn(node: HTMLElement, { up }: { up: boolean }) {
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) return { duration: 0 };
    const words = [...node.children] as HTMLElement[];
    const half = node.offsetHeight / Math.max(1, Math.round(node.offsetHeight / 24)) / 2;
    const begin = (i: number) => Math.min(i, 6) * LATER + (up ? 0 : 90);
    const long = up ? UP : DOWN;
    const duration = begin(words.length - 1) + long;
    return {
      duration,
      tick: (t: number, u: number) => {
        const time = (up ? u : t) * duration;
        words.forEach((word, i) => {
          const x = Math.min(1, Math.max(0, (time - begin(i)) / long));
          // The new side goes a little too far and settles, like something with weight.
          const angle = up ? cubicIn(x) * 90 : (backOut(x) - 1) * 90;
          const over = !up && x === 1;
          word.style.transform = over ? '' : `translateZ(${-half}px) rotateX(${angle}deg) translateZ(${half}px)`;
          word.style.opacity = over ? '' : `${Math.min(1, 1.15 - Math.abs(angle) / 90)}`;
        });
      },
    };
  }
</script>

<!-- Tells what happens now. It turns when something else begins, not with every number. -->
<span class="flip">
  {#key text}
    <span in:turn={{ up: false }} out:turn={{ up: true }}>{#each text.split(' ') as word, i (i)}{i ? ' ' : ''}<span class="word">{word}</span>{/each}</span>
  {/key}
</span>
