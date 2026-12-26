<script module lang="ts">
  import { Pace } from '../lib/pace.ts';

  /** One for all places that show the run, so that none of them begins anew. */
  const pace = new Pace();
</script>

<script lang="ts">
  import type { Run } from '../bridge/types.ts';
  import { turn } from '../lib/pace.ts';
  import { t } from '../texts/index.svelte.ts';

  let { run, label }: { run: Run; label: string } = $props();

  let time = $state(Date.now());
  $effect(() => {
    const timer = setInterval(() => (time = Date.now()), 400);
    return () => clearInterval(timer);
  });
  const at = $derived(pace.look(run, time));
  const percent = $derived(Math.floor(at.share * 100));
  const now = $derived(turn(run));
  const says = $derived(t(percent > Math.floor(at.sure * 100) ? 'shareAbout' : 'share', { x: percent }));
</script>

<span class="share num">{says}</span>
<div class="track" role="progressbar" aria-label={label} aria-valuemin="0" aria-valuemax="100" aria-valuenow={percent} aria-valuetext={says}>
  <!-- The part of the app that has its turn. Above it the pale part is estimated, the full one is known. -->
  {#if now}<div class="turn" style:left="{now.from * 100}%" style:width="{(now.to - now.from) * 100}%"></div>{/if}
  <div class="guess" style:width="{at.share * 100}%"></div>
  <div class="known" style:width="{at.sure * 100}%"></div>
</div>
