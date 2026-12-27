<script lang="ts">
  import { bridge } from '../bridge/index.ts';
  import { t } from '../texts/index.svelte.ts';
  import Glyph from './Glyph.svelte';

  /** Word for word what runs. Only asked for once somebody wants to see it. */
  let { count, read }: { count: number; read: () => string[] | Promise<string[]> } = $props();

  let open = $state(false);
  let lines = $state.raw<string[]>([]);
  let copy = $state<'copy' | 'copied' | 'copyFailed'>('copy');
  $effect(() => {
    if (!open) return;
    let old = false;
    copy = 'copy';
    Promise.resolve(read()).then((all) => old || (lines = all), console.error);
    return () => void (old = true);
  });

  async function copyAll() {
    copy = await bridge.copyText(lines.join('\r\n')).then(
      () => 'copied' as const,
      () => 'copyFailed' as const,
    );
  }
  /** What was just opened must not stay hidden below the edge. */
  function show({ currentTarget: e }: Event & { currentTarget: HTMLDetailsElement }) {
    open = e.open;
    if (e.open) requestAnimationFrame(() => e.scrollIntoView({ block: 'nearest', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' }));
  }
</script>

<details ontoggle={show}>
  <summary>{t('seeCommands', { n: count })}<Glyph name="down" /></summary>
  <pre>{lines.join('\n')}</pre>
  <button class="button" aria-live="polite" onclick={copyAll}>{t(copy)}</button>
</details>
