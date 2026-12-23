# rgb-lib in the browser

rgb-lib's wallet code, compiled to `wasm32-unknown-unknown`, on SQLite. It opens a backup made by native rgb-lib, changes the wallet and writes a backup that native rgb-lib restores.

This is a prototype. Use throwaway wallets only.

## Try the demo

    ./build.sh
    python3 -m http.server 8000

Open <http://localhost:8000/demo/>. The sample is a regtest wallet with NIA, CFA, UDA and IFA. Issue an asset and download the backup. Then restore it with native rgb-lib:

    cd driver && cargo run -- show /tmp/restored ~/Downloads/from-browser.bak

`build.sh` needs Rust 1.98 with the `wasm32-unknown-unknown` target, clang, curl, patch and wasm-bindgen-cli 0.2.130.

## Run the round trip

`roundtrip/run.sh none` uses two native wallets, A and B, on regtest:

1. A issues NIA, CFA, UDA and IFA. A and B send each asset both ways.
2. The browser opens the backup of A, receives 70 NIA and sends 33 NIA.
3. Native rgb-lib restores the backup that the browser wrote and goes online with the consistency check.
4. A and B send each asset both ways again.

After each step the script compares balances, transfers, unspents and allocations. At the end the balances of A and B must add up to the issued amount. `all` sends IFA, CFA and UDA in the browser. `out` and `outifa` make the backup while a send waits for the recipient.

## What is here

| Path | Holds |
|---|---|
| `../src`, `../migration` | rgb-lib with synchronous database calls on `sea-orm-sync` and `rusqlite` |
| `shims/` | What replaces files (in memory), HTTP (synchronous XMLHttpRequest) and the migrator |
| `patches/` | Small changes to `bdk_core`, `bdk_esplora` and `rgb-ops` for the clock, threads and files |
| `web/` | The functions the pages call |
| `demo/` | The demo page and its sample backup |
| `driver/` | The native side, on unmodified rgb-lib `96f4295e` |
| `roundtrip/` | The round-trip check |

`shims/migration/src/schema.rs` and `util.rs` come from `sea-orm-migration` 2.0.4 (MIT or Apache-2.0).

## Limits

- This branch builds only for the browser. The native build, the bindings and the tests of rgb-lib do not build on it.
- Synchronous HTTP freezes the page during a request and has no timeout. A release needs a Web Worker or asynchronous network calls.
- The wallet lives in memory. The page must save the backup.
- Not tested: BFA and mints, inflation, burn and link, multisig, Safari and mobile browsers.
