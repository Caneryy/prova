# Contributing

You need Rust, Node 24 and, for the contracts, the Stellar CLI 26.0.0. `rust-toolchain.toml` picks the Rust version.

```sh
cargo test                      # the engine, offline
(cd gate && cargo test)         # the Gate
./reproduce.sh                  # every example, offline
./build-site.sh                 # the browser engine and the page
(cd web && npm test)            # every page in a browser; uses testnet
./gate-proof.sh                 # what the Gate refuses, on testnet
./verify.sh                     # is the code on testnet this code?
```

- `src` is the engine and the command. `src/web.rs` is its way into the browser.
- `gate` is the contract, `demo` the contracts the examples use, `fixtures` their built code and saved state.
- `web` is the source of the page, `site` the result. Commit both, because `site` is what gets served.

Three rules:

- Prova never calls an upgrade safe, in any text.
- Every claim about a cause needs a test that shows it, and one that shows it staying quiet.
- If you change the Gate, its tests and `SECURITY.md` change with it.
