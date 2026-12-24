import { mount } from 'svelte';
import App from './App.svelte';
import { watchKeys } from './lib/keys.ts';
import { hideBrowser } from './lib/shell.ts';
import './styles/base.css';
import './styles/metal.css';
import './styles/list.css';
import './styles/right.css';
import './styles/settings.css';
import './styles/market.css';
import './styles/intro.css';

hideBrowser();
watchKeys();
mount(App, { target: document.body });
