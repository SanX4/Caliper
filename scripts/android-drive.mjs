// Drives the screens of the test build on the phone, through the debugging port
// of its web view. The counterpart of ui-drive.mjs.
import { adb, phone, sh, sleep, TRIAL } from './android-adb.mjs';
import { attach } from './ui-drive.mjs';

/** With `fresh`, the test build forgets its data first. */
export async function open({ fresh = false } = {}) {
  const device = phone();
  sh(`am force-stop ${TRIAL}`);
  if (fresh) sh(`pm clear ${TRIAL}`);
  sh(`am start -W -n ${TRIAL}/app.caliper.MainActivity`);
  let pid = '';
  for (let i = 0; i < 50 && !pid; i++) {
    const own = sh(`pidof ${TRIAL} || true`).trim();
    if (own && sh('cat /proc/net/unix').includes(`webview_devtools_remote_${own}`)) pid = own;
    else await sleep(100);
  }
  if (!pid) throw new Error('the web view did not open');
  // Windows keeps some ports to itself, so adb picks one.
  const port = Number(adb('forward', 'tcp:0', `localabstract:webview_devtools_remote_${pid}`));
  const driven = await attach(port);
  // The page's own talk with the app goes on; these answers are taken out of it.
  await driven.js(`(() => {
    const host = window.caliperHost, page = host.onmessage, mine = new Map(); let last = 0;
    host.onmessage = (e) => {
      const name = e.data.slice(1, e.data.indexOf('\\n'));
      const to = mine.get(name);
      if (!to) return page(e);
      mine.delete(name);
      to[e.data[0] === '+' ? 0 : 1](JSON.parse(e.data.slice(e.data.indexOf('\\n') + 1)));
    };
    window.testRpc = (method, params) => new Promise((ok, no) => {
      const id = 'test' + ++last;
      mine.set(id, [ok, (e) => no(new Error(method + ': ' + e.message))]);
      host.postMessage(id + ' rpc ' + method + '\\n' + JSON.stringify(params));
    });
  })()`);
  const rpc = (method, params = {}) => driven.js(`window.testRpc(${JSON.stringify(method)}, ${JSON.stringify(params)})`);
  const close = () => {
    driven.detach();
    adb('forward', '--remove', `tcp:${port}`);
  };
  return { ...driven, device, rpc, close };
}
