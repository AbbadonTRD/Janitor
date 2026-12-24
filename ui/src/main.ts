import { mount } from 'svelte';
import App from './App.svelte';
import { watchKeys } from './lib/keys.ts';
import { remember } from './lib/report.ts';
import { hideBrowser } from './lib/shell.ts';
import './styles/base.css';
import './styles/metal.css';
import './styles/list.css';
import './styles/right.css';
import './styles/settings.css';
import './styles/market.css';
import './styles/intro.css';
import './styles/report.css';

addEventListener('error', (e) => remember('window', e.error ?? e.message));
addEventListener('unhandledrejection', (e) => remember('window', e.reason));
hideBrowser();
watchKeys();
mount(App, { target: document.body });
