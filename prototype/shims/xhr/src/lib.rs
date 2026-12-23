//! One blocking HTTP request through a synchronous XMLHttpRequest.
use wasm_bindgen::prelude::*;
#[wasm_bindgen(inline_js = r#"
let n = 0;
export function sync_xhr(method, url, headers, body) {
  // XHR has no cache mode: without this Firefox may answer the chain tip from its HTTP cache
  if (method === 'GET') url += (url.includes('?') ? '&' : '?') + '_=' + Date.now() + (n++);
  const x = new XMLHttpRequest();
  x.open(method, url, false);
  x.overrideMimeType('text/plain; charset=x-user-defined');
  for (let i = 0; i < headers.length; i += 2) x.setRequestHeader(headers[i], headers[i + 1]);
  x.send(body.length ? body : null);
  const t = x.responseText, b = new Uint8Array(t.length);
  for (let i = 0; i < t.length; i++) b[i] = t.charCodeAt(i) & 0xff;
  return [x.status, b];
}
export function log_line(s) { (globalThis.LOG ??= []).push(s); console.log(s); }
"#)]
extern "C" {
    #[wasm_bindgen(catch)]
    fn sync_xhr(method: &str, url: &str, headers: js_sys::Array, body: &[u8]) -> Result<js_sys::Array, JsValue>;
    pub fn log_line(s: &str);
}
pub fn request(method: &str, url: &str, headers: &[(String, String)], body: &[u8]) -> Result<(u16, Vec<u8>), String> {
    let h = js_sys::Array::new();
    for (k, v) in headers { h.push(&k.as_str().into()); h.push(&v.as_str().into()); }
    let r = sync_xhr(method, url, h, body).map_err(|e| format!("{e:?}"))?;
    Ok((r.get(0).as_f64().unwrap() as u16, js_sys::Uint8Array::new(&r.get(1)).to_vec()))
}
