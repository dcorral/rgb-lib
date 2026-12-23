// Browser side of the round trip. ?s=<scenario>&phase=1|2. Phase 2 runs after a real page reload.
import init, * as rgb from '../pkg/web.js';
const q = new URLSearchParams(location.search), s = q.get('s'), phase = q.get('phase') || '1', p = s;
const log = (m) => fetch('/log?s=' + s, { method: 'POST', body: String(m) });
const step = (name, m = '') => log(`[phase ${phase}] ${name} ${m}`);
const run = async (...a) => { const r = await (await fetch('/driver', { method: 'POST', body: JSON.stringify([a[0], 'runs/' + s, ...a.slice(1)]) })).json(); if (r.rc) throw new Error(a[0] + ': ' + r.out); return r.val; };
const save = (name, body) => fetch(`/save?f=runs/${s}/${name}`, { method: 'POST', body });
const idb = () => new Promise((ok, no) => { const r = indexedDB.open('roundtrip', 1); r.onupgradeneeded = () => r.result.createObjectStore('w'); r.onsuccess = () => ok(r.result); r.onerror = () => no(r.error); });
const put = async (k, v) => { const d = await idb(); await new Promise((ok, no) => { const t = d.transaction('w', 'readwrite', { durability: 'strict' }); t.objectStore('w').put(v, k); t.oncomplete = ok; t.onerror = () => no(t.error); }); };
const get = async (k) => { const d = await idb(); return new Promise((ok) => { const r = d.transaction('w').objectStore('w').get(k); r.onsuccess = () => ok(r.result); }); };
const bal = () => { const a = JSON.parse(rgb.get_facts()).assets; return Object.entries(a).map(([k, v]) => `${k} ${v.settled}/${v.future}/${v.spendable} [${v.transfers.map((t) => t.kind + ':' + t.status).join(', ')}]`).join('; '); };
// another block may arrive between two indexer queries of a refresh: try again, and report each failure
const settle = async () => { for (let i = 0; i < 8; i++) { const r = rgb.refresh(); await step('refresh: confirmed', r); if (!JSON.stringify(JSON.parse(rgb.get_facts()).assets).includes('"Waiting')) return; await sleep(700); } throw new Error('not settled'); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
try {
  await init();
  const k = await (await fetch(`/runs/${s}/a.json`)).json(), ids = await (await fetch(`/runs/${s}/assets.json`)).json();
  if (phase === '1') {
    const bak = new Uint8Array(await (await fetch(`/runs/${s}/a.bak`)).arrayBuffer());
    let t = performance.now();
    rgb.restore(bak, 'password', k.mnemonic, '/w');
    await step('restore_backup + Wallet::load ok', `${bak.length} bytes, ${(performance.now() - t).toFixed(0)} ms`);
    await save('facts-2-browser.json', rgb.get_facts());
    await save('store-2-browser.json', rgb.store_facts());
    await step('read', bal());
    if (q.get('stop') !== 'read') {
      rgb.go_online();
      await step('go_online with consistency check ok');
      await step('refresh', rgb.refresh()); await step('after refresh', bal());
      if (p === 'all') {
        // the browser sends and receives each other asset type
        for (const [t, out, back] of [['IFA', '33', '7'], ['CFA', '21', '4'], ['UDA', 'nft', 'nft']]) {
          let tx = rgb.pay(await run('b-invoice', out), ids[t], out);
          await run('b-refresh'); await step(t + ' ack', rgb.refresh()); await run('mine', tx); await settle(); await run('b-refresh'); await step(t + ' sent ' + out, bal());
          tx = await run('b-send', rgb.new_invoice(back, false), ids[t], back);
          await step(t + ' consignment', rgb.refresh()); await run('b-refresh'); await run('mine', tx); await settle(); await run('b-refresh'); await step(t + ' received ' + back, bal());
        }
      }
      if (p === 'none') {
        // A receives 70 NIA from B: the browser takes the consignment from the proxy, validates and accepts it
        let inv = rgb.new_invoice('70', false);
        await step('browser invoice made');
        let tx = await run('b-send', inv, ids.NIA, '70');
        await step('refresh: consignment', rgb.refresh()); await step('after consignment', bal());
        await run('b-refresh'); await run('mine', tx);
        await settle(); await step('after confirmation', bal()); await run('b-refresh');
        // A sends 33 NIA to B: the browser builds, signs, commits, posts the consignment and broadcasts
        inv = await run('b-invoice', '33');
        tx = rgb.pay(inv, ids.NIA, '33');
        await step('browser sent', tx); await step('after send', bal());
        await run('b-refresh');
        await step('refresh: ack, broadcast', rgb.refresh()); await run('mine', tx);
        await settle(); await run('b-refresh'); await step('after send settled', bal());
      }
    }
    await save('facts-3-browser.json', rgb.get_facts());
    await save('store-3-browser.json', rgb.store_facts());
    t = performance.now();
    const out = rgb.backup('/w', 'password');
    await step('backup ok', `${out.length} bytes, ${(performance.now() - t).toFixed(0)} ms`);
    await put(s, out);
    await save('a-browser.bak', out);
    location.search = `?s=${s}&phase=2`;
  } else {
    // after the reload: open what the browser stored, only to compare
    const out = await get(s);
    rgb.restore(out, 'password', k.mnemonic, '/w');
    await save('facts-3-browser-reloaded.json', rgb.get_facts());
    await step('reloaded from IndexedDB', bal());
    await fetch('/done?s=' + s, { method: 'POST', body: 'ok' });
  }
} catch (e) {
  await log('FAILED ' + e + '\n' + (e.stack || '') + '\n' + (globalThis.LOG || []).join('\n'));
  await fetch('/done?s=' + s, { method: 'POST', body: 'failed' });
}
