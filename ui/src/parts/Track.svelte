<script lang="ts">
  import type { Run } from '../bridge/types.ts';
  import { progress } from '../lib/removal.ts';
  import { app } from '../lib/state.svelte.ts';

  let { run, label }: { run: Run; label: string } = $props();
  const share = $derived(progress(run, String, app.outside).share);
</script>

<div class="track" role="progressbar" aria-label={label} aria-valuemin="0" aria-valuemax="100" aria-valuenow={share === null ? undefined : Math.round(share * 100)}>
  <div class={{ unknown: share === null }} style:width={share === null ? undefined : `${share * 100}%`}></div>
</div>
