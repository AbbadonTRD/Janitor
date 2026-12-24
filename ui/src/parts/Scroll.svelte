<script lang="ts">
  const EDGE = 16;
  const CALM = 900;
  const LEAST = 32;

  let bar = $state.raw<{ x: number; y: number; height: number } | null>(null);
  let shown = $state(false);
  let area: HTMLElement | null = null;
  let held = false;
  let timer = 0;

  const scrolls = (e: Element): e is HTMLElement => e instanceof HTMLElement && e.scrollHeight > e.clientHeight + 1 && /auto|scroll/.test(getComputedStyle(e).overflowY);
  /** The part of the area where its content shows, without what lies over it. */
  function track(e: HTMLElement) {
    const style = getComputedStyle(e);
    const { top, right } = e.getBoundingClientRect();
    const [from, to] = [parseFloat(style.paddingTop), parseFloat(style.paddingBottom)];
    const room = Math.max(LEAST, e.clientHeight - from - to);
    const height = Math.max(LEAST, (room * e.clientHeight) / e.scrollHeight);
    return { x: right, y: top + from, room, height };
  }
  function show(e: HTMLElement) {
    area = e;
    const { x, y, room, height } = track(e);
    bar = { x, y: y + ((room - height) * e.scrollTop) / (e.scrollHeight - e.clientHeight), height };
    shown = true;
    clearTimeout(timer);
    if (!held) timer = window.setTimeout(() => (shown = false), CALM);
  }

  /** Somebody who goes to the edge is looking for it. */
  function near(e: PointerEvent) {
    if (held || !(e.target instanceof Element)) return;
    if (e.target.id === 'grip') return void (area && show(area));
    for (let at: Element | null = e.target; at; at = at.parentElement) {
      const { right } = at.getBoundingClientRect();
      if (right - e.clientX <= EDGE && right >= e.clientX && scrolls(at)) return show(at);
    }
  }

  function grab(e: PointerEvent) {
    if (e.button !== 0 || !area) return;
    e.preventDefault();
    const own = e.currentTarget as HTMLElement;
    const [at, from, begin] = [area, e.clientY, area.scrollTop];
    const { room, height } = track(at);
    held = true;
    own.setPointerCapture(e.pointerId);
    own.onpointermove = (m) => (at.scrollTop = begin + ((m.clientY - from) * (at.scrollHeight - at.clientHeight)) / (room - height || 1));
    own.onlostpointercapture = () => {
      own.onpointermove = own.onlostpointercapture = null;
      held = false;
      show(at);
    };
  }
</script>

<svelte:window onscrollcapture={(e) => e.target instanceof Element && scrolls(e.target) && show(e.target)} onpointermove={near} onresize={() => (shown = false)} />

<!-- Takes no room from the list and only shows while it is of use. Keyboard and wheel scroll without it. -->
{#if bar}
  <div
    id="grip"
    class={{ shown }}
    aria-hidden="true"
    style:left="{bar.x}px"
    style:height="{bar.height}px"
    style:top="{bar.y}px"
    onpointerdown={grab}
    onwheel={(e) => area && (area.scrollTop += e.deltaY)}
  ></div>
{/if}
