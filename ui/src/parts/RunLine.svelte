<script lang="ts">
  import { progress } from '../lib/removal.ts';
  import { size } from '../lib/format.ts';
  import { app } from '../lib/state.svelte.ts';
  import type { Run } from '../bridge/types.ts';
  import { t } from '../texts/index.svelte.ts';
  import Flip from './Flip.svelte';

  let { run }: { run: Run } = $props();

  const now = $derived(progress(run, size, app.outside));
  const says = $derived(t(...now.says));

  /** Without numbers, the time shows that it goes on. The first seconds nobody wonders. */
  const PATIENCE = 5;
  let seconds = $state(0);
  $effect(() => {
    void says;
    const start = Date.now();
    seconds = 0;
    const timer = setInterval(() => (seconds = Math.round((Date.now() - start) / 1000)), 1000);
    return () => clearInterval(timer);
  });
  const clock = $derived(`${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`);
</script>

<p class="now">
  <Flip text={says} />
  {#if now.amount}<span class="small num">{t(...now.amount)}</span>{:else if seconds >= PATIENCE}<span class="small num">{clock}</span>{/if}
</p>
