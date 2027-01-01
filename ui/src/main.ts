import { mount } from 'svelte';
import { invoke } from './lib/host';
import App from './App.svelte';
import { app } from './lib/app.svelte';
import { updates } from './lib/update.svelte';
import { productName } from './lib/i18n.svelte';
import './styles/tokens.css';
import './styles/base.css';
import './styles/phone.css';

// The window is still hidden here and stays so until everything is in place.
// Animation frames do not run in a hidden window, so do not wait for one.
document.title = productName;
await app.start();
void updates.start();
mount(App, { target: document.getElementById('app')! });
void invoke('ui_ready');
