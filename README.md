# MeshMind

**Version:** 0.1.2

[Русский](#русский) | [English](#english)

## Русский

MeshMind — экспериментальный кроссплатформенный прототип передачи файлов моделей ИИ по прямому TCP-соединению.

### Важно: ограничения безопасности
Это ранний прототип, а не готовая децентрализованная сеть. Пока нет обнаружения пиров через DHT, аутентификации пиров, шифрования соединения, проверки подписи модели или распределённого инференса. Не выставляйте узел в публичный Интернет и используйте только в доверенной сети.

### Сборка и тесты
```sh
cargo test --all-targets
cargo build --release
```

### Локальная проверка
Терминал 1:
```sh
mkdir -p store
printf 'Hello MeshMind\n' > store/hello.txt
cargo run --release -- serve --bind 127.0.0.1:7001 --root ./store
```

Терминал 2:
```sh
cargo run --release -- fetch --peer 127.0.0.1:7001 --name hello.txt --out-dir ./downloads
```

В Windows PowerShell создайте папку командой `New-Item -ItemType Directory -Force store`, затем `Set-Content store/hello.txt "Hello MeshMind"`. Команды `serve` и `fetch` запускайте в разных окнах терминала.

### Команды
- `meshmind serve --bind 0.0.0.0:7000 --root ./store` — раздавать файлы из каталога.
- `meshmind fetch --peer 127.0.0.1:7000 --name model.gguf --out-dir ./downloads` — скачать файл.

## English

MeshMind is an experimental cross-platform prototype for transferring AI model files over direct TCP connections.

### Security limitations
This is an early prototype, not a production-ready decentralized network. DHT peer discovery, peer authentication, encrypted transport, signed model verification, and distributed inference are not implemented. Do not expose it to the public Internet; use only on trusted networks.

### Build and test
```sh
cargo test --all-targets
cargo build --release
```

### Local test
Terminal 1:
```sh
mkdir -p store
printf 'Hello MeshMind\n' > store/hello.txt
cargo run --release -- serve --bind 127.0.0.1:7001 --root ./store
```

Terminal 2:
```sh
cargo run --release -- fetch --peer 127.0.0.1:7001 --name hello.txt --out-dir ./downloads
```

In Windows PowerShell, create the folder with `New-Item -ItemType Directory -Force store`, then run `Set-Content store/hello.txt "Hello MeshMind"`. Run `serve` and `fetch` in separate terminal windows.

### Commands
- `meshmind serve --bind 0.0.0.0:7000 --root ./store` — serve files from a directory.
- `meshmind fetch --peer 127.0.0.1:7000 --name model.gguf --out-dir ./downloads` — download a file.

## Roadmap
1. Add libp2p transport, Kademlia DHT, peer discovery, and encrypted connections.
2. Add signed model manifests or Merkle-root verification and multi-peer chunk scheduling.
3. Add resumable downloads and peer availability tracking.
4. Explore scheduling independent inference requests across workers.

## License
MIT (see LICENSE).
