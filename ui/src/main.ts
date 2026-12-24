import { mount } from 'svelte';
import { invoke } from '@tauri-apps/api/core';
import App from './App.svelte';
import { app } from './lib/app.svelte';
import { productName } from './lib/i18n.svelte';
import './styles/tokens.css';
import './styles/base.css';

// The window is still hidden here and stays so until everything is in place.
// Animation frames do not run in a hidden window, so do not wait for one.
document.title = productName;
await app.start();
mount(App, { target: document.getElementById('app')! });
void invoke('ui_ready');
