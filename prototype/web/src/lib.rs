//! Wallet A in the browser: rgb-lib's own wallet code over SQLite in memory, an in-memory directory and synchronous XHR.
use rgb_lib::wallet::{
    AssetFilter, IndexerConfig, Invoice, Online, OnlineOptions, Recipient, RecipientType, RgbWalletOpsOffline,
    RgbWalletOpsOnline, TransferScope, Wallet, WitnessData,
};
use rgb_lib::{Assignment, ReceiveAmountPolicy};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;
include!("../../common/facts.rs");
fn now() -> u64 { (js_sys::Date::now() / 1000.0) as u64 }
thread_local! { static W: RefCell<Option<(Wallet, Option<Online>)>> = const { RefCell::new(None) }; }
fn with<T>(f: impl FnOnce(&mut Wallet, &mut Option<Online>) -> T) -> T { W.with_borrow_mut(|w| { let w = w.as_mut().unwrap(); f(&mut w.0, &mut w.1) }) }
fn amt(s: &str) -> Assignment { if s == "nft" { Assignment::NonFungible } else { Assignment::Fungible(s.parse().unwrap()) } }
#[wasm_bindgen(start)]
pub fn start() { std::panic::set_hook(Box::new(|i| xhr::log_line(&format!("PANIC {i}")))); }
/// `restore_backup` then `Wallet::load`, both rgb-lib's. Without a mnemonic the wallet is watch-only.
#[wasm_bindgen]
pub fn restore(bytes: &[u8], password: &str, mnemonic: Option<String>, dir: &str) -> Result<(), String> {
    memfs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let f = format!("{dir}.bak");
    memfs::write(&f, bytes).map_err(|e| e.to_string())?;
    rgb_lib::wallet::restore_backup(&f, password, dir).map_err(|e| e.to_string())?;
    // rgb-lib restores into a directory named after the fingerprint
    let fp = memfs::read_dir(dir).map_err(|e| e.to_string())?.flatten().find(|e| e.file_type().is_ok_and(|t| t.is_dir()));
    let fp = fp.ok_or("empty backup")?.file_name().to_string_lossy().into_owned();
    let w = Wallet::load(dir, &fp, mnemonic).map_err(|e| e.to_string())?;
    W.with_borrow_mut(|x| *x = Some((w, None)));
    Ok(())
}
/// Issue an NIA asset. It changes the wallet and the RGB store and needs no network.
#[wasm_bindgen]
pub fn issue(ticker: &str, name: &str, amount: u32) -> Result<String, String> {
    with(|w, _| w.issue_asset_nia(ticker.into(), name.into(), 0, vec![amount.into()]).map(|a| a.asset_id).map_err(|e| e.to_string()))
}
/// Name, ticker, schema and balance of every asset.
#[wasm_bindgen]
pub fn assets() -> Result<String, String> {
    with(|w, _| w.list_assets(vec![]).map_err(|e| e.to_string()).and_then(|a| serde_json::to_string(&a).map_err(|e| e.to_string())))
}
#[wasm_bindgen]
pub fn get_facts() -> String { with(|w, _| facts(w).to_string()) }
#[wasm_bindgen]
pub fn go_online() { with(|w, on| *on = Some(online(w))) }
#[wasm_bindgen]
pub fn refresh() -> String {
    with(|w, on| {
        let r = w.refresh(on.clone().unwrap(), None, vec![], false).unwrap();
        w.get_btc_balance(on.clone(), false).unwrap();
        format!("{r:?}")
    })
}
#[wasm_bindgen]
pub fn new_invoice(amount: &str, witness: bool) -> String { with(|w, on| invoice(w, on.clone().unwrap(), None, amt(amount), witness)) }
#[wasm_bindgen]
pub fn pay(inv: &str, asset: &str, amount: &str) -> String { with(|w, on| send(w, on.clone().unwrap(), inv, asset, amt(amount))) }
/// rgb-lib's backup of the wallet, as bytes.
#[wasm_bindgen]
pub fn backup(dir: &str, password: &str) -> Vec<u8> {
    let f = format!("{dir}-out-{}.bak", memfs::dump("/").len());
    with(|w, _| w.backup(&f, password).unwrap());
    memfs::read(&f).unwrap()
}
/// The content of the RGB store.
#[wasm_bindgen]
pub fn store_facts() -> String { with(|w, _| w.store_facts().unwrap().to_string()) }
