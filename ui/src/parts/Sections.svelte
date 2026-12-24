<script lang="ts">
  import { GROUPS, type Group } from '../bridge/types.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';

  const count = $derived(Map.groupBy(app.programs, (p) => p.group));
  /** The pages below the groups, in order. Their names in the texts are the same. */
  const pages = $derived([
    { id: 'updates', count: app.updates.known.length },
    { id: 'install', count: 0 },
    { id: 'space', count: 0 },
    { id: 'devices', count: app.devices.fresh },
    { id: 'history', count: 0 },
  ] as const);

  function show(group: Group | 'all') {
    app.group = group;
    app.open('programs');
  }
</script>

<nav id="sections" aria-label={t('sections')}>
  {#each ['all', ...GROUPS] as const as group (group)}
    <button aria-pressed={app.section === 'programs' && app.group === group} onclick={() => show(group)}>
      <span class="clip">{t(group)}</span>
      <span>{group === 'all' ? app.programs.length : (count.get(group)?.length ?? 0)}</span>
    </button>
  {/each}
  <div class="pages">
    {#each pages as { id, count } (id)}
      <button aria-pressed={app.section === id} onclick={() => app.open(id)}>
        <span class="clip">{t(id)}</span>
        {#if count}<span>{count}</span>{/if}
      </button>
    {/each}
  </div>
  <div class="last">
    <button aria-pressed={app.section === 'settings'} onclick={() => app.open('settings')}>
      <span class="clip">{t('settings')}</span>
    </button>
  </div>
</nav>
