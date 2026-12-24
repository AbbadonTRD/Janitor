<script lang="ts">
  import { cubicInOut } from 'svelte/easing';

  let { text }: { text: string } = $props();

  /** Two sides of a cube: the old one leaves over the top, the new one comes up from below. */
  function turn(node: HTMLElement, { up }: { up: boolean }) {
    const half = node.offsetHeight / 2;
    return {
      duration: matchMedia('(prefers-reduced-motion: reduce)').matches ? 0 : 560,
      easing: cubicInOut,
      css: (_: number, u: number) => `transform: translateZ(${-half}px) rotateX(${(up ? u : -u) * 90}deg) translateZ(${half}px); opacity: ${1 - u * 0.75}`,
    };
  }
</script>

<!-- Tells what happens now. It turns when something else begins, not with every number. -->
<span class="flip">
  {#key text}<span in:turn={{ up: false }} out:turn={{ up: true }}>{text}</span>{/key}
</span>
