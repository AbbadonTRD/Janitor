<script lang="ts">
  import { counts, FILTER_TEXT, FILTERS } from '../lib/filters.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';

  const count = $derived(counts(app.programs.filter((p) => app.group === 'all' || p.group === app.group), app));
</script>

<div class="filters" role="group" aria-label={t('filters')}>
  {#each FILTERS as filter (filter)}
    <!-- One that is on stays, otherwise nobody could switch it off. -->
    {#if count[filter] || app.filters.includes(filter)}
      <button aria-pressed={app.filters.includes(filter)} onclick={() => app.toggleFilter(filter)}>{t(FILTER_TEXT[filter])} <span class="num">{count[filter]}</span></button>
    {/if}
  {/each}
</div>
