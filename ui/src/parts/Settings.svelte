<script lang="ts">
  import { BRIGHTNESS } from '../bridge/types.ts';
  import { app } from '../lib/state.svelte.ts';
  import { START } from '../lib/widths.ts';
  import { language, t } from '../texts/index.svelte.ts';
  import AiChoice from './AiChoice.svelte';
  import Colors from './Colors.svelte';
  import Helper from './Helper.svelte';
  import Options from './Options.svelte';

  const LANGUAGES = [
    { value: 'de', label: 'Deutsch', lang: 'de' },
    { value: 'en', label: 'English', lang: 'en' },
    { value: 'fr', label: 'Français', lang: 'fr' },
    { value: 'it', label: 'Italiano', lang: 'it' },
  ] as const;

  const KEEP = { '30': 30, '90': 90, always: null } as const;

  function resetSizes() {
    app.set('panes', START.panes);
    app.set('columns', START.columns);
    app.set('window', null);
  }
</script>

<div class="settings">
  <h1>{t('settings')}</h1>

  <h2>{t('language')}</h2>
  <p>{t('languageHint')}</p>
  <Options label={t('language')} value={language()} options={[...LANGUAGES]} pick={(value) => app.set('language', value)} />

  <h2>{t('brightness')}</h2>
  <p>{t('brightnessHint')}</p>
  <Options
    label={t('brightness')}
    value={app.settings.brightness}
    options={BRIGHTNESS.map((value) => ({ value, label: t(value) }))}
    pick={(value) => app.set('brightness', value)}
  />

  <h2>{t('highlight')}</h2>
  <Colors />

  <h2>{t('keepBackups')}</h2>
  <p>{t('keepBackupsHint')}</p>
  <Options
    label={t('keepBackups')}
    value={app.settings.keepBackups === null ? 'always' : `${app.settings.keepBackups}`}
    options={[{ value: '30', label: t('days', { n: 30 }) }, { value: '90', label: t('days', { n: 90 }) }, { value: 'always', label: t('always') }]}
    pick={(value) => app.set('keepBackups', KEEP[value])}
  />

  <h2>{t('ai')}</h2>
  <p>{t('aiHint')}</p>
  <AiChoice />

  <h2><Helper /></h2>
  <p>{t('helperWhy')}</p>
  <p>{t('helperCan')}</p>
  <p>{t('helperName')}</p>

  <h2>{t('sizes')}</h2>
  <p>{t('sizesHint')}</p>
  <button class="button" onclick={resetSizes}>{t('resetSizes')}</button>

  <h2>{t('introduction')}</h2>
  <p>{t('introductionHint')}</p>
  <button class="button" aria-disabled={app.running || undefined} onclick={() => app.running || (app.intro = true)}>{t('introStart')}</button>
</div>
