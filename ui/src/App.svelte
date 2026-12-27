<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { innerWidth } from 'svelte/reactivity/window';
  import { bridge } from './bridge/index.ts';
  import type { Panes } from './bridge/types.ts';
  import { bundle } from './lib/bundle.svelte.ts';
  import { paint } from './lib/color.ts';
  import { market } from './lib/market.svelte.ts';
  import { isGone, screen } from './lib/removal.ts';
  import { app } from './lib/state.svelte.ts';
  import { LIMITS, paneWidths, START } from './lib/widths.ts';
  import Aim from './parts/Aim.svelte';
  import Devices from './parts/Devices.svelte';
  import History from './parts/History.svelte';
  import Intro from './parts/Intro.svelte';
  import Managers from './parts/Managers.svelte';
  import AppList from './parts/AppList.svelte';
  import AppListRight from './parts/AppListRight.svelte';
  import Market from './parts/Market.svelte';
  import Menu from './parts/Menu.svelte';
  import MarketRight from './parts/MarketRight.svelte';
  import NotStarted from './parts/NotStarted.svelte';
  import Packages from './parts/Packages.svelte';
  import Programs from './parts/Programs.svelte';
  import ReportPage from './parts/ReportPage.svelte';
  import Right from './parts/Right.svelte';
  import Sections from './parts/Sections.svelte';
  import Separator from './parts/Separator.svelte';
  import Scroll from './parts/Scroll.svelte';
  import Settings from './parts/Settings.svelte';
  import Tip from './parts/Tip.svelte';
  import Space from './parts/Space.svelte';
  import Strip from './parts/Strip.svelte';
  import TitleBar from './parts/TitleBar.svelte';
  import Updates from './parts/Updates.svelte';
  import { language, t } from './texts/index.svelte.ts';

  $effect.pre(() => paint(app.dark, app.preview?.color ?? app.settings.color, app.preview?.customColor ?? app.settings.customColor));
  $effect.pre(() => {
    document.documentElement.lang = language();
  });

  /** Widths while the pointer still holds a line. */
  let held = $state.raw<Panes | null>(null);
  let grabbed: Panes | null = null;
  /** The settings need no column on the right, they get its space. What a run needs from the person is shown everywhere. */
  const column = $derived(!app.ready || app.section !== 'settings' || app.shown !== null);
  const sides = $derived<(keyof Panes)[]>(column ? ['left', 'right'] : ['left']);
  const panes = $derived(paneWidths(innerWidth.current ?? 1240, held ?? app.settings.panes));

  function moveLine(side: keyof Panes, dx: number, last: boolean) {
    grabbed ??= panes;
    const wanted = { ...app.settings.panes, [side]: grabbed[side] + (side === 'left' ? dx : -dx) };
    held = { ...wanted, [side]: paneWidths(innerWidth.current ?? 1240, wanted)[side] };
    if (!last) return;
    app.set('panes', held);
    held = grabbed = null;
  }

  /** Whoever goes on with something else has read the result. */
  function elsewhere(e: Event) {
    const target = e.target as Element;
    if (target.closest?.('#right, .bottom, .title, .separator, #grip')) return;
    // Looking around leaves the run in view, choosing something needs the column.
    app.goOn(e.type === 'click' && !!target.closest?.('#middle :is(.line, .tile, .sets button, .entry, .choose, .toggle, .bar .button, .link, .report *):not(.locked, [aria-disabled])'));
  }

  /** The person has to do something. That must never go unseen. */
  const needed = $derived(app.run !== null && screen(app.run, () => '', '', app.outside).yours);
  $effect(() => {
    if (needed) app.watching = true;
  });

  $effect(() => {
    const ids = app.run?.kind === 'install' ? app.run.items.filter(isGone).map((i) => i.id) : [];
    if (ids.length) untrack(() => market.arrived(ids));
  });

  const entries = $derived(app.menu?.items() ?? []);
  $effect(() => {
    if (app.menu && !entries.length) app.menu = null;
  });
  function closeMenu(back: boolean) {
    const from = app.menu?.from;
    app.menu = null;
    if (back) from?.()?.focus({ preventScroll: true });
  }

  /** Memory is only read while somebody can see it. */
  let visible = $state(!document.hidden);
  let listed = $state(false);
  const watching = $derived(listed && visible && app.section === 'programs');
  $effect(() => {
    if (!watching) return;
    bridge.watchMemory(true).catch(console.error);
    return () => void bridge.watchMemory(false).catch(console.error);
  });

  /** After the picture is on the screen. Only fires once the window is visible. */
  const painted = () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));

  async function begin() {
    await app.start();
    await tick();
    bridge.mark('page');
    if (app.failed) return;
    await painted();
    bridge.mark('list');
    listed = true;
    app.greet();
    bridge.crashed().then((crashed) => (app.report.crashed = crashed), console.error);
    await bridge.refresh();
  }
  void begin();
</script>

<svelte:window onclickcapture={elsewhere} oncontextmenucapture={elsewhere} oninputcapture={elsewhere} />
<svelte:document onvisibilitychange={() => (visible = !document.hidden)} />

<div id="app" class={{ narrow: panes.narrow, stripped: app.report.aiming || (app.run !== null && !app.shown) }} style:--left="{panes.left}px" style:--right="{panes.narrow || !column ? 0 : panes.right}px">
  <TitleBar />
  {#if app.ready}
    <!-- Nothing behind the introduction can be reached. -->
    <div class="behind" inert={app.intro}>
      <Sections narrow={panes.narrow} />
      <main id="middle">
        {#if app.section === 'programs'}<Programs />
        {:else if app.section === 'updates'}<Updates />
        {:else if app.section === 'space'}<Space />
        {:else if app.section === 'devices'}<Devices />
        {:else if app.section === 'history'}<History />
        {:else if app.section === 'install' && bundle.opened}<AppList />
        {:else if app.section === 'install'}<Market />
        {:else if app.section === 'managers'}<Managers />
        {:else if app.section === 'packages'}<Packages />
        {:else if app.section === 'report'}<ReportPage />
        {:else}<Settings />{/if}
      </main>
      {#if app.section === 'install' && !app.shown && (bundle.opened || bundle.speaks)}<AppListRight narrow={panes.narrow} />
      {:else if app.section === 'install' && !app.shown}<MarketRight narrow={panes.narrow} />{:else if column}<Right narrow={panes.narrow} />{/if}
      {#if app.report.aiming}<Aim />{:else if app.run && !app.shown}<Strip run={app.run} />{/if}
      {#if !panes.narrow}
        {#each sides as side (side)}
          <Separator
            class="separator {side}"
            label={t(side === 'left' ? 'widthLeft' : 'widthRight')}
            value={panes[side]}
            limits={LIMITS[side]}
            step={16}
            move={(dx, last) => moveLine(side, dx, last)}
            fit={() => app.set('panes', { ...app.settings.panes, [side]: START.panes[side] })}
          />
        {/each}
      {/if}
    </div>
    {#if app.intro}<Intro />{/if}
  {:else if app.failed}<NotStarted />{/if}
</div>
{#if app.menu && entries.length}
  {#key app.menu}<Menu label={app.menu.label} items={entries} x={app.menu.x} y={app.menu.y} ends={app.menu.ends} keys={app.menu.keys} close={closeMenu} />{/key}
{/if}
{#if app.ready}<Tip /><Scroll />{/if}
