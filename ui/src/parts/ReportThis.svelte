<script lang="ts">
  import type { Run } from '../bridge/types.ts';
  import { itemState, note } from '../lib/removal.ts';
  import { problems, unnamed } from '../lib/report.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';

  let { run }: { run: Run } = $props();
  const wrong = $derived(problems(run));

  /** Everything Janitor knows about it is in the report already. */
  async function begin() {
    const lines = wrong.map((i) => t('reportFinished', { x: i.name, s: `${t(itemState(i, run))}. ${i.note ? t(...note(unnamed(i.note), run.kind)) : ''}`.trim() }));
    await app.report.take(document.querySelector('#right'));
    app.report.begin(lines.join('\n'), run);
    app.open('report');
  }
</script>

{#if wrong.length}<button class="link report-this" onclick={begin}>{t('reportThis')}</button>{/if}
