<script lang="ts">
  import { bridge } from '../bridge/index.ts';
  import { join } from '../lib/format.ts';
  import { managerOf, nameOf } from '../lib/managers.ts';
  import { startNote } from '../lib/removal.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';
  import Commands from './Commands.svelte';
  import Glyph from './Glyph.svelte';
  import Mark from './Mark.svelte';
  import Steps from './Steps.svelte';

  /** What one program brought, another one may use as well. All others keep the parts of a package to themselves. */
  const SHARED = ['pip', 'vcpkg', 'apt'];

  const { managers } = app;
  const chosen = $derived(managers.chosen.filter((p) => !app.changing.has(p.id)));
  /** Built here or from a folder. No registry has it. */
  const own = $derived(chosen.filter((p) => p.foreign).map((p) => p.name));
  const from = $derived([...new Set(chosen.map((p) => managerOf(p.id) ?? ''))]);
  const shared = $derived(from.filter((key) => SHARED.includes(key)).map(nameOf));
</script>

{#if chosen.length}
  <div class="about">
    <h2 tabindex="-1">{chosen.length === 1 ? chosen[0]!.name : t('packagesSelected', { n: chosen.length })}</h2>
  </div>
  <div class="do">
    {#if app.startError !== null}<p class="notice" role="alert">{t('startFailed')} {t(...startNote(app.startError))}</p>{/if}
    <div class="buttons">
      <button class="button main" aria-disabled={app.starting || undefined} onclick={() => app.starting || app.uninstall(chosen.map((p) => p.id))}>{t('removePackages', { n: chosen.length })}</button>
    </div>
    {#if app.running && !app.starting}<p class="small">{t('startsAfter')}</p>{/if}
  </div>
  <div class="body">
    <Steps
      steps={[
        ...(from.includes('choco') ? [{ glyph: 'ask' as const, title: t('stepAsk', { b: app.yes }), text: t('stepAskText', { n: 1 }), yours: true }] : []),
        ...(shared.length ? [{ glyph: 'report' as const, title: t('packagesShared'), text: t('packagesSharedText', { L: join(shared) }) }] : []),
        ...(own.length ? [{ glyph: 'report' as const, title: t('packagesKept'), text: t('packagesOwn', { n: own.length, L: join(own) }) }] : []),
        ...(own.length < chosen.length ? [{ glyph: 'backup' as const, title: t(own.length ? 'packagesOthers' : 'packagesKept'), text: t('packagesKeptText') }] : []),
      ]}
    />
    {#if chosen.length > 1}
      <ul class="picks">
        {#each chosen as p (p.id)}
          <li class="pick">
            <Mark id={p.id} name={p.name} size={20} /><span class="clip">{p.name}</span>
            <button class="drop" aria-label={t('deselect', { x: p.name })} onclick={() => managers.pick([p.id], false)}><Glyph name="clear" /></button>
          </li>
        {/each}
      </ul>
    {/if}
    <Commands count={chosen.length} read={async () => (await Promise.all(chosen.map((p) => bridge.packageCommand('uninstall', p.id)))).filter((line) => line !== null)} />
  </div>
{:else}
  <div class="about">
    <h2 tabindex="-1">{t('nothingSelected')}</h2>
    <p>{t('packagesHint')}</p>
  </div>
  {#if app.startError !== null}<div class="do"><p class="notice" role="alert">{t('startFailed')} {t(...startNote(app.startError))}</p></div>{/if}
{/if}
