# MeshMind

Cross-platform Rust prototype for peer-to-peer distribution of large AI model files.

**Status:** early prototype. This is not yet a production-ready decentralized network: the current version uses direct TCP connections and does not implement DHT peer discovery, authenticated peer identities, encrypted transport, multi-peer scheduling, or distributed inference. Do not expose it to the public Internet.

## Build and test

```sh
cargo test
cargo build --release
```

## Local test

Terminal 1:
```sh
mkdir -p store
printf 'Hello MeshMind\n' > store/hello.txt
cargo run --release -- serve --bind 127.0.0.1:7001 --root ./store
```

Terminal 2:
```sh
cargo run --release -- fetch --peer 127.0.0.1:7001 --name hello.txt --out-dir ./downloads
cat ./downloads/hello.txt
```

Windows PowerShell: use `New-Item -ItemType Directory -Force store`, `Set-Content store/hello.txt "Hello MeshMind"`, then run the same `cargo run` commands in separate terminals.

## CLI
- `meshmind serve --bind 0.0.0.0:7000 --root ./store`
- `meshmind fetch --peer 127.0.0.1:7000 --name model.gguf --out-dir ./downloads`

## Releases
The GitHub Actions workflow builds Windows, Linux, and macOS binaries when a version tag such as `v0.1.0` is pushed. See the repository Releases page. A successful release build is required before binaries are downloadable.

## Security limitations
This prototype uses direct TCP without encryption or peer authentication. SHA-256 digests are logged for received chunks but are not compared to a trusted manifest; they do not prove model authenticity. Only simple filenames are accepted. Use only on trusted networks; do not expose to the public Internet or run untrusted files.

## Roadmap
1. libp2p transport, Kademlia DHT, peer discovery, and encrypted connections.
2. Signed model manifests / Merkle-root verification and multi-peer chunk scheduling.
3. Resumable downloads and peer availability tracking.
4. A scheduler for independent inference requests across workers.
5. Explore tensor/model parallel inference after measuring request-distribution performance.

## License
MIT (see LICENSE).
