<script lang="ts">
  import { GROUPS, type Group } from '../bridge/types.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';
  import Glyph from './Glyph.svelte';

  let { narrow }: { narrow: boolean } = $props();

  const count = $derived(Map.groupBy(app.programs, (p) => p.group));
  /** The pages below the groups, in order. Their names in the texts are the same. */
  const pages = $derived([
    { id: 'updates', count: app.updates.known.length },
    { id: 'install', count: 0 },
    { id: 'managers', count: 0 },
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
  <!-- Not a group of programs, but what people look for in the same place. Most have none of these. -->
  {#if app.managers.packages.length}
    <button aria-pressed={app.section === 'packages'} onclick={() => app.open('packages')}>
      <span class="clip">{t('packages')}</span>
      <span>{app.managers.packages.length}</span>
    </button>
  {/if}
  <div class="pages">
    {#each pages as { id, count } (id)}
      <button aria-pressed={app.section === id} onclick={() => app.open(id)}>
        <span class="clip">{t(narrow && id === 'managers' ? 'managersShort' : id)}</span>
        {#if count}<span>{count}</span>{/if}
      </button>
    {/each}
  </div>
  <div class="last">
    {#each ['report', 'settings'] as const as id (id)}
      <button aria-pressed={app.section === id} aria-label={t(id)} data-tip={narrow && id === 'report' ? t(id) : undefined} onclick={() => app.open(id)}>
        <!-- There is no room for one more word at the top. -->
        {#if narrow && id === 'report'}<Glyph name="report" />{:else}<span class="clip">{t(id)}</span>{/if}
      </button>
    {/each}
  </div>
</nav>
