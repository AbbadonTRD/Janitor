<script lang="ts">
  import { bridge } from '../bridge/index.ts';
  import { app } from '../lib/state.svelte.ts';
  import { t } from '../texts/index.svelte.ts';
  import Glyph from './Glyph.svelte';

  let maximized = $state(false);
  /** The keyboard stays in the introduction, the mouse still reaches the window. */
  const tabindex = $derived(app.intro ? -1 : undefined);
  bridge.window.onMaximized((now) => (maximized = now));
</script>

<header class="title" data-tauri-drag-region>
  <b>Janitor</b>
  <div>
    <button {tabindex} aria-label={t('minimize')} onclick={bridge.window.minimize}><Glyph name="minimize" /></button>
    <button {tabindex} aria-label={t(maximized ? 'restore' : 'maximize')} onclick={bridge.window.maximize}>
      <Glyph name={maximized ? 'restore' : 'maximize'} />
    </button>
    <button {tabindex} aria-label={t('close')} onclick={bridge.window.close}><Glyph name="exit" /></button>
  </div>
</header>
