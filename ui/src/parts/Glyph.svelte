<script module lang="ts">
  export type GlyphName = keyof typeof SHAPES;
  const SHAPES = {
    minimize: [10, 'M0 5.5h10'],
    maximize: [10, 'M.5.5h9v9h-9z'],
    restore: [10, 'M2.5 2.5v-2h7v7h-2M.5 2.5h7v7h-7z'],
    exit: [10, 'M.5.5l9 9M9.5.5l-9 9'],
    clear: [10, 'M1 1l8 8M9 1L1 9'],
    up: [10, 'm2 6.5 3-3 3 3'],
    down: [10, 'm2 3.5 3 3 3-3'],
    check: [12, 'm2.4 6.4 2.5 2.5 4.8-5.6'],
    dash: [12, 'M3 6h6'],
    plus: [12, 'M6 2v8M2 6h8'],
    back: [12, 'M11 6H1M4.5 2.5 1 6l3.5 3.5'],
    out: [12, 'M5 2.5H2.5v7h7V7M7 2.5h2.5V5M9.3 2.7 5.6 6.4'],
    // What happened
    remove: [16, 'M2.5 4.5h11M6 4.5V2.8h4v1.7M4 4.5l.6 8.7h6.8l.6-8.7M6.8 7v3.8M9.2 7v3.8'],
    backup: [16, 'M2.5 3h11v3.2h-11zM3.5 6.2V13h9V6.2M6.5 8.8h3'],
    update: [16, 'M8 13V3M4 7l4-4 4 4'],
    install: [16, 'M8 2.5v7.7M4.5 6.8 8 10.2l3.5-3.4M2.5 13.3h11'],
    // What will happen
    ask: [16, 'M8 1.8 13 3.6v4c0 3-2 5.3-5 6.6-3-1.3-5-3.6-5-6.6v-4zM5.7 7.9l1.7 1.7 3-3.4'],
    window: [16, 'M2 3h12v10H2zM2 6h12M4 4.5h.01'],
    done: [16, 'M8 2.2a5.8 5.8 0 1 0 0 11.6A5.8 5.8 0 0 0 8 2.2M5.4 8.2l1.8 1.8 3.4-3.9'],
    report: [16, 'M2.2 2.8h11.6v8.4H8.2l-3.2 2.6v-2.6H2.2zM8 5v2.8M8 9.3h.01'],
    // Devices
    graphics: [16, 'M1.8 4h12.4v7.5H1.8zM4.5 11.5v2.2M10.5 6a1.8 1.8 0 1 0 0 3.6 1.8 1.8 0 0 0 0-3.6M4.3 6.5h2.2M4.3 9h2.2'],
    chipset: [16, 'M4.5 4.5h7v7h-7zM6.5 2v2.5M9.5 2v2.5M6.5 11.5V14M9.5 11.5V14M2 6.5h2.5M2 9.5h2.5M11.5 6.5H14M11.5 9.5H14'],
    network: [16, 'M1.8 6.6a8.8 8.8 0 0 1 12.4 0M4.2 9.2a5.4 5.4 0 0 1 7.6 0M6.6 11.8a2 2 0 0 1 2.8 0'],
    sound: [16, 'M2.5 6.2v3.6H5l3.5 2.7v-9L5 6.2zM11 6a3 3 0 0 1 0 4M12.8 4.2a5.6 5.6 0 0 1 0 7.6'],
    alignLeft: [12, 'M1 2.5h10M1 6h6M1 9.5h8.5'],
    alignCenter: [12, 'M1 2.5h10M3 6h6M1.8 9.5h8.4'],
    alignRight: [12, 'M1 2.5h10M5 6h6M2.5 9.5H11'],
  } as const;
</script>

<script lang="ts">
  let { name }: { name: GlyphName } = $props();
  const [box, path] = $derived(SHAPES[name]);
</script>

<svg viewBox="0 0 {box} {box}" aria-hidden="true"><path d={path} /></svg>
