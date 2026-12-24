import { mount } from 'svelte';
import { watchKeys } from '../lib/keys.ts';
import { hideBrowser } from '../lib/shell.ts';
import '../styles/base.css';
import './setup.css';
import Setup from './Setup.svelte';

hideBrowser();
watchKeys();
mount(Setup, { target: document.body });
