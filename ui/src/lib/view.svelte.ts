import { language } from '../texts/index.svelte.ts';
import { technical } from './report.ts';
import { app } from './state.svelte.ts';

/** What the person has in front of them, for a report. */
class View {
  details = $derived.by(() => {
    const { report, settings, dark } = app;
    const seen = `page ${report.from}, ${language()}, ${dark ? 'dark' : 'light'}, color ${settings.color}, window ${innerWidth} x ${innerHeight}, ${Math.round(devicePixelRatio * 100)} %`;
    return technical(report.info, seen, app.run ?? report.run, report.failures);
  });
}
export const view = new View();
