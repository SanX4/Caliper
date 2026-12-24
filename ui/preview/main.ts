// The app's own screens in a browser, with sample data: ?lang=en&theme=light
import { mount } from 'svelte';
import App from '../src/App.svelte';
import { app } from '../src/lib/app.svelte';
import '../src/styles/tokens.css';
import '../src/styles/base.css';
import { startBackend } from './backend';

const query = new URLSearchParams(location.search);
const language = query.get('lang') === 'en' ? 'en' : 'fa';
const theme = query.get('theme') === 'light' ? 'light' : 'dark';
const backend = startBackend(
  language === 'fa' ? { language, theme, calendar: 'jalali', week_start: 6 } : { language, theme, calendar: 'gregorian', week_start: 1 },
);
if (query.has('empty')) backend.clear();
await app.start();
mount(App, { target: document.getElementById('app')! });
Object.assign(window, { preview: backend });
