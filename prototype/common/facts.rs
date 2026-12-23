// The facts compared between native rgb-lib and the browser, read with the public API of rgb-lib.
pub fn facts(w: &mut Wallet) -> Value {
    let btc = w.get_btc_balance(None, true).unwrap();
    let a = w.list_assets(vec![]).unwrap();
    let mut ids: Vec<(String, String)> = vec![];
    ids.extend(a.nia.unwrap_or_default().into_iter().map(|x| ("NIA".to_string(), x.asset_id)));
    ids.extend(a.cfa.unwrap_or_default().into_iter().map(|x| ("CFA".to_string(), x.asset_id)));
    ids.extend(a.uda.unwrap_or_default().into_iter().map(|x| ("UDA".to_string(), x.asset_id)));
    ids.extend(a.ifa.unwrap_or_default().into_iter().map(|x| ("IFA".to_string(), x.asset_id)));
    let mut assets = serde_json::Map::new();
    for (schema, id) in ids {
        let b = w.get_asset_balance(id.clone()).unwrap();
        let mut t: Vec<Value> = w
            .list_transfers(AssetFilter::Id(id.clone()), TransferScope::All)
            .unwrap()
            .into_iter()
            .map(|t| json!({"idx": t.idx, "kind": format!("{:?}", t.kind), "status": format!("{:?}", t.status),
                "assignments": format!("{:?}", t.assignments), "txid": t.txid, "recipient_id": t.recipient_id,
                "change": format!("{:?}", t.change_utxos), "receive_utxo": format!("{:?}", t.receive_utxo)}))
            .collect();
        t.sort_by_key(|x| x["idx"].as_i64());
        assets.insert(schema, json!({"asset_id": id, "settled": b.settled, "future": b.future, "spendable": b.spendable, "transfers": t}));
    }
    let mut u: Vec<Value> = w
        .list_unspents(None, false, true)
        .unwrap()
        .into_iter()
        .map(|u| {
            let mut al: Vec<String> = u.rgb_allocations.iter().map(|x| format!("{:?} {:?} settled={}", x.asset_id, x.assignment, x.settled)).collect();
            al.sort();
            json!({"outpoint": format!("{}:{}", u.utxo.outpoint.txid, u.utxo.outpoint.vout), "sats": u.utxo.btc_amount,
                "colorable": u.utxo.colorable, "exists": u.utxo.exists, "pending_blinded": u.pending_blinded, "allocations": al})
        })
        .collect();
    u.sort_by_key(|x| x["outpoint"].as_str().unwrap().to_string());
    json!({"vanilla": btc.vanilla, "colored": btc.colored, "assets": assets, "unspents": u})
}

pub fn exp() -> u64 {
    now() + 7200
}

pub fn invoice(w: &mut Wallet, on: Online, asset: Option<String>, assignment: Assignment, witness: bool) -> String {
    // an invoice without an asset ID cannot ask for a non-fungible assignment
    let assignment = if assignment == Assignment::NonFungible { Assignment::Any } else { assignment };
    let ep = vec!["rpc://127.0.0.1:3000/json-rpc".to_string()];
    let r = if witness {
        w.witness_receive(Some(on), asset, assignment, ReceiveAmountPolicy::Whatever, exp(), ep, 1, None, None, None)
    } else {
        w.blind_receive(Some(on), asset, assignment, ReceiveAmountPolicy::Whatever, exp(), ep, 1, None, None)
    };
    r.unwrap().invoice
}

pub fn send(w: &mut Wallet, on: Online, inv: &str, asset: &str, assignment: Assignment) -> String {
    let inv = Invoice::new(inv.to_string()).unwrap().invoice_data();
    let witness = rgb_lib::wallet::RecipientInfo::new(inv.recipient_id.clone()).unwrap().recipient_type == RecipientType::Witness;
    let r = Recipient {
        recipient_id: inv.recipient_id,
        witness_data: witness.then(|| WitnessData { amount_sat: 1000, blinding: None }),
        assignment,
        transport_endpoints: inv.transport_endpoints,
        public_key: inv.public_key,
        encryption: inv.encryption,
        expiration_timestamp: inv.expiration_timestamp,
    };
    w.send(on, HashMap::from([(asset.to_string(), vec![r])]), false, 1, 1, exp() - 3600, Some("rpc://127.0.0.1:3000/json-rpc".into())).unwrap().txid
}

pub fn online(w: &mut Wallet) -> Online {
    w.go_online(OnlineOptions {
        indexer_config: IndexerConfig::Esplora { url: "http://127.0.0.1:8094/regtest/api".to_string() },
        skip_consistency_check: false,
        vanilla_sync_lookback: 20,
        failed_witness_receive_grace_secs: 0,
        proxy_auth_keys: HashMap::new(),
        evm_chains: HashMap::new(),
    })
    .unwrap()
}
