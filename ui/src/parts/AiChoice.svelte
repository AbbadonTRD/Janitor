<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { bridge } from '../bridge/index.ts';
  import { AI_SERVICES, type AiService } from '../bridge/types.ts';
  import { AI_NAMES, troubleText } from '../lib/ai.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t, type Key } from '../texts/index.svelte.ts';
  import Confirm from './Confirm.svelte';
  import Options from './Options.svelte';

  /** Where a key comes from, and what many people take for one. */
  const ACCOUNTS = {
    claude: { page: 'platform.claude.com', plan: 'Claude Pro' },
    chatGpt: { page: 'platform.openai.com', plan: 'ChatGPT Plus' },
  } as const;

  const id = $props.id();
  const service = $derived(app.settings.ai?.service ?? null);
  const x = $derived(service ? AI_NAMES[service] : '');
  let asking = $state(false);
  let failed = $state<Key | null>(null);
  /** What Ollama has. Null as long as nobody knows. */
  let models = $state.raw<string[] | null>(null);
  /** Whether Windows has a key. The key itself never comes back. */
  let hasKey = $state<boolean | null>(null);
  let key = $state('');
  let field = $state<HTMLInputElement>();
  let kept = $state<HTMLElement>();

  function pick(value: AiService | 'off') {
    if (value !== (service ?? 'off')) app.set('ai', value === 'off' ? null : { service: value, model: null });
  }
  const use = (model: string) => app.set('ai', { service: 'ollama', model });

  /** Only the last question counts, the person may have gone on meanwhile. */
  let asked = 0;
  async function look() {
    if (!service || asking) return;
    const own = ++asked;
    asking = true;
    try {
      if (service === 'ollama') {
        const found = await bridge.aiModels();
        if (own !== asked) return;
        if (!found.length) throw 'noModel';
        models = found;
        // The chosen one may be gone. Only a name that is there can answer.
        if (!found.includes(app.settings.ai?.model ?? '')) use(found[0]!);
      } else {
        const there = await bridge.aiHasKey(service);
        if (own === asked) hasKey = there;
      }
    } catch (e) {
      if (own === asked) failed = troubleText(e);
    } finally {
      if (own === asked) asking = false;
    }
  }
  $effect(() => {
    void service;
    untrack(() => {
      [asking, failed, models, hasKey, key] = [false, null, null, null, ''];
      void look();
    });
    return () => void asked++;
  });

  async function save(e: SubmitEvent) {
    e.preventDefault();
    const [about, text] = [service, key.trim()];
    if (!about || !text || asking) return;
    asking = true;
    failed = null;
    try {
      await bridge.aiSaveKey(about, text);
      if (about !== service) return;
      [hasKey, key] = [true, ''];
      await tick();
      kept?.focus();
    } catch {
      if (about === service) failed = 'aiKeyNotSaved';
    } finally {
      if (about === service) asking = false;
    }
  }
  async function forget() {
    const about = service;
    if (!about) return;
    failed = null;
    try {
      await bridge.aiDeleteKey(about);
      if (about !== service) return;
      hasKey = false;
      await tick();
      field?.focus();
    } catch {
      if (about === service) failed = 'aiKeyNotDeleted';
    }
  }
</script>

<!-- Which AI explains, and what it needs for that. Stands on its own, without the settings around it. -->
<div class="ai">
  <Options
    label={t('ai')}
    value={service ?? 'off'}
    options={[{ value: 'off', label: t('aiOff') }, ...AI_SERVICES.map((value) => ({ value, label: AI_NAMES[value] }))]}
    {pick}
  />
  {#if service === 'ollama'}
    {#if !models}
      <p role="status">{asking || !failed ? t('aiLooking') : t(failed, { x })}</p>
      {#if failed}<button class="button" aria-disabled={asking || undefined} onclick={look}>{t('checkAgain')}</button>{/if}
    {:else if models.length === 1}
      <p>{t('aiModel', { m: models[0]! })}</p>
    {:else}
      <p>{t('aiModels')}</p>
      <Options label={t('aiModels')} value={app.settings.ai?.model ?? ''} options={models.map((value) => ({ value, label: value }))} pick={use} />
    {/if}
    <p>{t('aiSent', { x })}</p>
    <p>{t('aiHere')}</p>
  {:else if service}
    {const { page, plan } = $derived(ACCOUNTS[service])}
    {#if hasKey}
      <p tabindex="-1" bind:this={kept}><b>{t('aiKeySaved')}</b>. {t('aiKeyKept')}</p>
      {#key service}<Confirm label={t('aiKeyDelete')} question={t('aiKeyDeleteNow', { x })} yes={t('aiKeyDelete')} go={forget} />{/key}
    {:else if hasKey === false}
      <form onsubmit={save}>
        <label for="{id}-key"><b>{t('aiKey', { x })}</b></label>
        <p id="{id}-from">{t('aiKeyFrom', { p: page })}</p>
        <input id="{id}-key" type="password" autocomplete="off" spellcheck="false" maxlength="600" aria-describedby="{id}-from" bind:value={key} bind:this={field} />
        <button class="button" aria-disabled={!key.trim() || asking || undefined}>{t('aiKeySave')}</button>
      </form>
    {/if}
    {#if failed}<p class="notice" role="alert">{t(failed, { x })}</p>{/if}
    <p>{t('aiSent', { x })}</p>
    <p>{t('aiBilled', { a: plan })}</p>
  {/if}
</div>
