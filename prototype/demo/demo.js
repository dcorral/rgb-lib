import init, * as rgb from '../pkg/web.js';
const $ = (id) => document.getElementById(id), status = (m, bad = false) => { $('status').textContent = m; $('status').className = bad ? 'bad' : ''; };
let n = 0, dir, password, known;
const show = () => {
  const lists = JSON.parse(rgb.assets()), rows = Object.entries(lists).flatMap(([type, l]) => (l ?? []).map((a) => [type.toUpperCase(), a]));
  $('assets').replaceChildren(...rows.map(([type, a]) => {
    const tr = document.createElement('tr'), id = a.asset_id;
    if (known && !known.has(id)) tr.className = 'new';
    tr.append(...[type, a.name, a.ticker ?? '', a.balance.settled].map((v, i) => { const td = document.createElement('td'); td.textContent = v; if (i === 3) td.className = 'n'; return td; }));
    return tr;
  }));
  known ??= new Set(rows.map(([, a]) => a.asset_id));
  const f = JSON.parse(rgb.get_facts());
  $('sats').textContent = `${f.vanilla.settled.toLocaleString()} sats of plain bitcoin, ${f.colored.settled.toLocaleString()} sats under ${f.unspents.filter((u) => u.colorable).length} RGB outputs.`;
};
const open = (bytes, pw) => {
  try {
    const t = performance.now(), d = '/w' + n++;
    rgb.restore(bytes, pw, undefined, d);
    dir = d; password = pw; known = undefined;
    show(); $('wallet').hidden = false;
    status(`Opened ${(bytes.length / 1024).toFixed(0)} KB in ${(performance.now() - t).toFixed(0)} ms.`);
  } catch (e) { status(`rgb-lib refused the backup: ${e}`, true); }
};
$('open').onsubmit = async (e) => { e.preventDefault(); const f = new FormData(e.target); open(new Uint8Array(await f.get('file').arrayBuffer()), f.get('password')); };
$('sample').onclick = async () => open(new Uint8Array(await (await fetch('sample.bak')).arrayBuffer()), 'password');
$('issue').onsubmit = (e) => {
  e.preventDefault(); const f = new FormData(e.target);
  try { rgb.issue(f.get('ticker'), f.get('name'), Number(f.get('amount'))); show(); status(`Issued ${f.get('amount')} ${f.get('ticker')} in the browser.`); } catch (x) { status(`rgb-lib refused the issue: ${x}`, true); }
};
$('save').onclick = () => {
  const a = document.createElement('a'); a.href = URL.createObjectURL(new Blob([rgb.backup(dir, password)])); a.download = 'from-browser.bak'; a.click();
  status('Backup written by rgb-lib in the browser.');
};
try { await init(); document.querySelectorAll('button:disabled').forEach((b) => { b.disabled = false; }); status('Ready.'); } catch (e) { status(`Could not start: ${e}`, true); }
