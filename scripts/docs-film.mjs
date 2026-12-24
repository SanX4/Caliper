// The moving preview: the real app, driven like a person would, with a drawn
// pointer. Its frames and their times go to .cache/film; docs-film.py joins them.
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { root, sleep } from './ui-drive.mjs';

export async function film({ app, id, VIEW, s, asAi }) {
  const dir = join(root, '.cache/film');
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });

  const arrow = () => app.js(`(() => {
    if (document.getElementById('film-pointer')) return;
    const p = document.createElement('div');
    p.id = 'film-pointer';
    p.innerHTML = '<svg width="22" height="28" viewBox="0 0 22 28"><path d="M2 2v20l5.2-4.6 3.4 7.8 4-1.8-3.4-7.6H18z" fill="#fff" stroke="#000" stroke-width="1.6" stroke-linejoin="round"/></svg>';
    p.style.cssText = 'position:fixed;left:0;top:0;z-index:99999;pointer-events:none;will-change:transform';
    document.documentElement.append(p);
    addEventListener('pointermove', (e) => (p.style.transform = 'translate(' + e.clientX + 'px,' + e.clientY + 'px)'), true);
  })()`);
  let at = { x: 700, y: 420 };
  const move = async (x, y, buttons = 0, ms = 420) => {
    const from = { ...at }, start = Date.now();
    for (let k = 0; k < 1; ) {
      k = Math.min(1, (Date.now() - start) / ms);
      const e = k < 0.5 ? 4 * k ** 3 : 1 - (-2 * k + 2) ** 3 / 2;
      at = { x: from.x + (x - from.x) * e, y: from.y + (y - from.y) * e };
      await app.mouse('mouseMoved', at.x, at.y, { buttons });
      await sleep(8);
    }
  };
  const press = async (selector, dx = 0, dy = 0) => {
    const b = await app.box(selector);
    await move(b.x + dx, b.y + dy);
    await sleep(90);
    await app.mouse('mousePressed', at.x, at.y);
    await sleep(70);
    await app.mouse('mouseReleased', at.x, at.y);
  };
  const view = async (n, rest = 1300) => {
    await app.js(`document.querySelectorAll('nav .lists .link').forEach((e, i) => (e.dataset.film = i))`);
    await press(`nav [data-film="${n}"]`);
    await sleep(rest);
  };
  const write = async (text) => { for (const c of text) { await app.type(c); await sleep(38); } };

  await arrow();
  await move(700, 421, 0, 50);
  const frames = [];
  app.events.set('Page.screencastFrame', ({ data, sessionId, metadata }) => {
    app.send('Page.screencastFrameAck', { sessionId });
    frames.push([metadata.timestamp * 1000, data]);
  });
  await app.send('Page.startScreencast', { format: 'jpeg', quality: 90, everyNthFrame: 1 });
  await sleep(900);
  await app.key('KeyN');
  await sleep(350);
  await write(s.typed);
  await sleep(650);
  await app.key('Enter');
  await sleep(700);
  await app.key('Escape');
  await sleep(500);
  await press(`[data-id="${id[6]}"] [role=checkbox]`);
  await sleep(1100);
  await press(`[data-id="${id[0]}"] .title`);
  await sleep(1500);
  await app.key('Escape');
  await sleep(400);
  // An AI adds two tasks.
  await asAi('add_tasks', ({ tasks: [{ title: 'Book the train to Hamburg', due: 'today 11:00', estimate_min: 15 }, { title: 'Send the invoice', project: 'Website', due: 'today', estimate_min: 10 }] }));
  await sleep(2100);
  await view(VIEW.planner);
  await view(VIEW.calendar, 500);
  await app.js(`(() => { const h = document.querySelector('.hours'); h.scrollTo({ top: h.scrollHeight * 8 / 24, behavior: 'smooth' }); })()`);
  await sleep(1200);
  await press('.bar .tabs button:nth-of-type(3)');
  await sleep(1200);
  await view(VIEW.boards, 900);
  const card = await app.box('.panels [data-card]');
  const to = await app.box('.panels > :nth-child(2) .cards');
  await move(card.x, card.y);
  await app.mouse('mousePressed', at.x, at.y);
  await sleep(120);
  await move(to.x, to.y - to.h / 2 + 60, 1, 750);
  await sleep(250);
  await app.mouse('mouseReleased', at.x, at.y);
  await sleep(1200);
  await view(VIEW.stats, 1700);
  await view(VIEW.today, 1200);
  await app.send('Page.stopScreencast');
  frames.forEach(([, data], i) => writeFileSync(join(dir, `${String(i).padStart(4, '0')}.jpg`), Buffer.from(data, 'base64')));
  writeFileSync(join(dir, 'times.json'), JSON.stringify(frames.map(([t]) => t - frames[0][0])));
  console.log(`${frames.length} frames, ${((frames.at(-1)[0] - frames[0][0]) / 1000).toFixed(1)} s`);
}
