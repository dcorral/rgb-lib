//! Native rgb-lib side of the backup round trip. Wallet A and B live in <dir>/a and <dir>/b.
use rgb_lib::keys::{WitnessVersion, generate_keys};
use rgb_lib::wallet::{
    AssetFilter, DatabaseType, IndexerConfig, Invoice, Online, OnlineOptions, Recipient, RecipientType,
    RgbWalletOpsOffline, RgbWalletOpsOnline, SinglesigKeys, TransferScope, Wallet, WalletData, WitnessData,
};
use rgb_lib::{AssetSchema, Assignment, BitcoinNetwork, ReceiveAmountPolicy};
use serde_json::{Value, json};
use std::collections::HashMap;

include!("../../common/facts.rs");

const HELPER: &str = "http://127.0.0.1:8080";
fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()
}
fn sleep(ms: u64) {
    std::thread::sleep(std::time::Duration::from_millis(ms))
}
fn tip() -> u64 {
    minreq::get("http://127.0.0.1:8094/regtest/api/blocks/tip/height").send().ok().and_then(|r| r.as_str().ok()?.parse().ok()).unwrap_or(0)
}
fn mine(n: u32) {
    let r: Value = serde_json::from_str(minreq::post(format!("{HELPER}/mine")).with_header("Content-Type", "application/json").with_body(json!({"blocks": n}).to_string()).with_timeout(60).send().unwrap().as_str().unwrap()).unwrap();
    let h = r["height"].as_u64().unwrap();
    for _ in 0..200 {
        if tip() >= h { sleep(500); return; }
        sleep(200);
    }
    panic!("indexer did not reach {h}");
}
fn wait_tx(txid: &str) {
    // the miner's node must know the TX before it mines
    for _ in 0..100 {
        if minreq::get(format!("http://127.0.0.1:8094/regtest/api/tx/{txid}")).send().map(|r| r.status_code == 200).unwrap_or(false) { sleep(1500); return; }
        sleep(200);
    }
    panic!("tx {txid} not seen");
}
/// Mine until the TX is in a block: the miner's node gets it from the indexer's node a moment later.
fn mine_tx(txid: &str) {
    wait_tx(txid);
    for _ in 0..20 {
        mine(1);
        let r = minreq::get(format!("http://127.0.0.1:8094/regtest/api/tx/{txid}/status")).send().unwrap();
        if r.as_str().unwrap().contains("\"confirmed\":true") { return; }
        sleep(1000);
    }
    panic!("tx {txid} not mined");
}
fn confirm_utxos(w: &mut Wallet, on: &Online) {
    for _ in 0..20 {
        if w.get_btc_balance(Some(on.clone()), false).unwrap().colored.settled > 0 { return; }
        sleep(1000);
        mine(1);
    }
    panic!("UTXOs not confirmed");
}
fn fund(addr: &str) {
    let r = minreq::post(format!("{HELPER}/fund")).with_header("Content-Type", "application/json").with_body(json!({"address": addr, "amount": "0.01"}).to_string()).with_timeout(60).send().unwrap();
    assert_eq!(r.status_code, 200, "{}", r.as_str().unwrap());
    sleep(2500);
}
fn read(p: &str) -> Value { serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap() }
fn write(p: &str, v: &Value) { std::fs::write(p, serde_json::to_string_pretty(v).unwrap()).unwrap() }
fn create(dir: &str, who: &str) -> Wallet {
    let data_dir = format!("{dir}/{who}");
    std::fs::create_dir_all(&data_dir).unwrap();
    let keys = generate_keys(BitcoinNetwork::Regtest, WitnessVersion::Taproot);
    write(&format!("{dir}/{who}.json"), &json!({"mnemonic": keys.mnemonic, "fp": keys.master_fingerprint}));
    Wallet::new(WalletData {
        data_dir, bitcoin_network: BitcoinNetwork::Regtest, database_type: DatabaseType::Sqlite, max_allocations_per_utxo: 5,
        supported_schemas: vec![AssetSchema::Nia, AssetSchema::Uda, AssetSchema::Cfa, AssetSchema::Ifa],
        allow_reckless_schemas: false, address_reuse_vanilla: false, address_reuse_colored_auto: false,
    }, SinglesigKeys::from_keys(&keys, None)).unwrap()
}
fn load(dir: &str, who: &str, sub: &str) -> Wallet {
    let k = read(&format!("{dir}/{who}.json"));
    Wallet::load(&format!("{dir}/{sub}"), k["fp"].as_str().unwrap(), Some(k["mnemonic"].as_str().unwrap().into())).unwrap()
}
fn refresh(w: &mut Wallet, on: &Online) {
    let r = w.refresh(on.clone(), None, vec![], false).unwrap();
    for (i, x) in r { if let Some(f) = x.failure { println!("refresh failure of transfer {i}: {f:?}"); } }
}
/// Refresh both sides around a block until the transfer settles on both.
fn settle(a: &mut Wallet, oa: &Online, b: &mut Wallet, ob: &Online, txid: &str) {
    refresh(b, ob); // the receiver takes the consignment and ACKs
    refresh(a, oa); // the sender sees the ACK and broadcasts
    mine_tx(txid);
    // another block may arrive between two indexer queries of a refresh: try again
    for _ in 0..8 {
        refresh(b, ob);
        refresh(a, oa);
        if !waiting(a) && !waiting(b) { return; }
        sleep(700);
    }
    panic!("transfer {txid} did not settle");
}
fn waiting(w: &mut Wallet) -> bool {
    let f = facts(w);
    f["assets"].as_object().unwrap().values().flat_map(|a| a["transfers"].as_array().unwrap()).any(|t| t["status"].as_str().unwrap().starts_with("Waiting"))
}
fn amt(s: &str) -> Assignment { if s == "nft" { Assignment::NonFungible } else { Assignment::Fungible(s.parse().unwrap()) } }
fn line(tag: &str, f: &Value) {
    println!("{tag}: vanilla={} colored={}", f["vanilla"], f["colored"]);
    for (s, a) in f["assets"].as_object().unwrap() {
        let t: Vec<String> = a["transfers"].as_array().unwrap().iter().map(|t| format!("{}:{}", t["kind"].as_str().unwrap(), t["status"].as_str().unwrap())).collect();
        println!("{tag}:   {s} settled={} future={} spendable={} transfers=[{}]", a["settled"], a["future"], a["spendable"], t.join(", "));
    }
}
fn bal(w: &Wallet, id: &str) -> u64 { w.get_asset_balance(id.to_string()).map(|b| b.settled).unwrap_or(0) }

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = a[1].as_str();
    match a[0].as_str() {
        // setup <dir> <none|out|in>: issue, transfer both ways, settle, optionally leave a transfer waiting, back up
        "setup" => {
            std::fs::create_dir_all(dir).unwrap();
            let (mut wa, mut wb) = (create(dir, "a"), create(dir, "b"));
            fund(&wa.get_address().unwrap());
            fund(&wb.get_address().unwrap());
            let (oa, ob) = (online(&mut wa), online(&mut wb));
            wa.create_utxos(oa.clone(), false, Some(10), None, 1, false).unwrap();
            wb.create_utxos(ob.clone(), false, Some(10), None, 1, false).unwrap();
            confirm_utxos(&mut wa, &oa);
            confirm_utxos(&mut wb, &ob);
            let media = format!("{dir}/media.txt");
            std::fs::write(&media, "media of the round trip").unwrap();
            let nia = wa.issue_asset_nia("RTN".into(), "Round trip NIA".into(), 0, vec![1000]).unwrap().asset_id;
            let cfa = wa.issue_asset_cfa("Round trip CFA".into(), None, 0, vec![500], Some(media.clone())).unwrap().asset_id;
            let uda = wa.issue_asset_uda("RTU".into(), "Round trip UDA".into(), None, 0, Some(media), vec![]).unwrap().asset_id;
            let ifa = wa.issue_asset_ifa(Some("RTI".into()), "Round trip IFA".into(), 0, vec![800], vec![200], None, false, None, false).unwrap().asset_id;
            write(&format!("{dir}/assets.json"), &json!({"NIA": nia, "CFA": cfa, "UDA": uda, "IFA": ifa}));
            line("A issued", &facts(&mut wa));
            for (id, out, back) in [(&nia, "300", "50"), (&cfa, "200", "30"), (&uda, "nft", "nft"), (&ifa, "100", "20")] {
                let inv = invoice(&mut wb, ob.clone(), None, amt(out), false);
                let tx = send(&mut wa, oa.clone(), &inv, id, amt(out));
                settle(&mut wa, &oa, &mut wb, &ob, &tx);
                let inv = invoice(&mut wa, oa.clone(), None, amt(back), id == &nia);
                let tx = send(&mut wb, ob.clone(), &inv, id, amt(back));
                settle(&mut wb, &ob, &mut wa, &oa, &tx);
            }
            match a[2].as_str() {
                "out" => { let inv = invoice(&mut wb, ob.clone(), None, amt("40"), false); let tx = send(&mut wa, oa.clone(), &inv, &nia, amt("40")); println!("pending send {tx}"); }
                "outifa" => { let inv = invoice(&mut wb, ob.clone(), None, amt("40"), false); let tx = send(&mut wa, oa.clone(), &inv, &ifa, amt("40")); println!("pending send {tx}"); }
                "in" => { let inv = invoice(&mut wa, oa.clone(), None, amt("25"), false); let tx = send(&mut wb, ob.clone(), &inv, &nia, amt("25")); println!("pending receive {tx}"); }
                _ => {}
            }
            wa.get_btc_balance(Some(oa.clone()), false).unwrap();
            let f = facts(&mut wa);
            line("A at backup", &f);
            line("B at backup", &facts(&mut wb));
            write(&format!("{dir}/facts-1-native.json"), &f);
            wa.backup(&format!("{dir}/a.bak"), "password").unwrap();
            println!("backup {} bytes", std::fs::metadata(format!("{dir}/a.bak")).unwrap().len());
        }
        // show <new dir> <backup>: restore a backup with native rgb-lib, watch-only, and print its assets
        "show" => {
            std::fs::create_dir_all(dir).unwrap();
            rgb_lib::wallet::restore_backup(&a[2], "password", dir).unwrap();
            let fp = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap()).find(|e| e.path().is_dir()).unwrap().file_name();
            let w = Wallet::load(dir, fp.to_str().unwrap(), None).unwrap();
            let l = w.list_assets(vec![]).unwrap();
            for x in l.nia.unwrap_or_default() { println!("NIA {} {}: {}", x.ticker, x.name, x.balance.settled); }
            for x in l.cfa.unwrap_or_default() { println!("CFA {}: {}", x.name, x.balance.settled); }
            for x in l.uda.unwrap_or_default() { println!("UDA {} {}: {}", x.ticker, x.name, x.balance.settled); }
            for x in l.ifa.unwrap_or_default() { println!("IFA {}: {}", x.name, x.balance.settled); }
        }
        "b-invoice" => { let mut w = load(dir, "b", "b"); let on = online(&mut w); println!("OUT {}", invoice(&mut w, on, None, amt(&a[2]), false)); }
        "b-send" => { let mut w = load(dir, "b", "b"); let on = online(&mut w); println!("OUT {}", send(&mut w, on, &a[2], &a[3], amt(&a[4]))); }
        "b-refresh" => { let mut w = load(dir, "b", "b"); let on = online(&mut w); refresh(&mut w, &on); line("B", &facts(&mut w)); println!("OUT ok"); }
        "mine" => { mine_tx(&a[2]); println!("OUT ok"); }
        // finish <dir> <backup> <sub>: restore, compare offline, go online with the check, refresh, settle, transfer both ways
        "finish" => {
            let sub = a[3].as_str();
            std::fs::create_dir_all(format!("{dir}/{sub}")).unwrap();
            rgb_lib::wallet::restore_backup(&a[2], "password", &format!("{dir}/{sub}")).unwrap();
            println!("restore_backup ok");
            let mut wa = load(dir, "a", sub);
            println!("Wallet::load ok");
            let f = facts(&mut wa);
            write(&format!("{dir}/facts-4-{sub}-loaded.json"), &f);
            line("A restored", &f);
            let oa = online(&mut wa);
            println!("go_online with consistency check ok");
            refresh(&mut wa, &oa);
            wa.get_btc_balance(Some(oa.clone()), false).unwrap();
            let f = facts(&mut wa);
            write(&format!("{dir}/facts-4-{sub}-refreshed.json"), &f);
            line("A refreshed", &f);
            let mut wb = load(dir, "b", "b");
            let ob = online(&mut wb);
            // settle what was waiting when the backup was made
            for _ in 0..2 {
                refresh(&mut wb, &ob); refresh(&mut wa, &oa); refresh(&mut wb, &ob); sleep(2000); mine(1); refresh(&mut wb, &ob); refresh(&mut wa, &oa);
            }
            line("A before final sends", &facts(&mut wa));
            line("B before final sends", &facts(&mut wb));
            let ids = read(&format!("{dir}/assets.json"));
            for (s, issued, out, back) in [("NIA", 1000, "60", "10"), ("CFA", 500, "15", "5"), ("IFA", 800, "15", "5"), ("UDA", 1, "nft", "nft")] {
                let Some(id) = ids[s].as_str() else { continue };
                let issued = ids["issued"][s].as_u64().unwrap_or(issued);
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let inv = invoice(&mut wb, ob.clone(), None, amt(out), false);
                    let tx = send(&mut wa, oa.clone(), &inv, id, amt(out));
                    settle(&mut wa, &oa, &mut wb, &ob, &tx);
                    println!("{s} after A->B {out}: A={} B={}", bal(&wa, id), bal(&wb, id));
                    let inv = invoice(&mut wa, oa.clone(), None, amt(back), false);
                    let tx = send(&mut wb, ob.clone(), &inv, id, amt(back));
                    settle(&mut wb, &ob, &mut wa, &oa, &tx);
                }));
                let (x, y) = (bal(&wa, id), bal(&wb, id));
                println!("{s} after B->A {back}: A={x} B={y} sum={} issued={issued} {}", x + y, if r.is_ok() && x + y == issued { "PASS" } else { "FAIL" });
            }
            line("A final", &facts(&mut wa));
            line("B final", &facts(&mut wb));
        }
        x => panic!("unknown command {x}"),
    }
}
