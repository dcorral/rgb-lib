#!/bin/bash
# run.sh <none|all|out|outifa>: native wallets A and B trade, the backup of A goes through the browser, native rgb-lib restores it and
# trades again. Needs ../build.sh, Firefox, Python 3, and a regtest with Esplora on 8094, an RGB proxy on 3000 and the helper on 8080:
# `tests/regtest.sh start` of https://github.com/UTEXO-Protocol/rgb-lib-wasm.
set -e; cd "$(dirname "$0")/.."; s=${1:-none}; d=runs/$s; D=driver/target/debug/driver; C=roundtrip/cmp.py
(cd driver && cargo build --locked); rm -rf "$d"; mkdir -p "$d" logs
$D setup $d $s > logs/$s-setup.log
python3 roundtrip/serve.py $s
python3 $C $d/facts-1-native.json $d/facts-2-browser.json
python3 $C $d/facts-3-browser.json $d/facts-3-browser-reloaded.json
$D finish $d $d/a-browser.bak restored > logs/$s-finish.log
python3 $C $d/facts-3-browser.json $d/facts-4-restored-loaded.json
grep "PASS\|FAIL" logs/$s-finish.log; ! grep -q FAIL logs/$s-finish.log
