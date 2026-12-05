use anyhow::{bail, Context, Result};
use clap::{CommandFactory, Parser, Subcommand};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use tokio::{
    fs::{self, File},
    io::{AsyncBufReadExt, AsyncReadExt, AsyncSeekExt, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream},
};
use tracing::{error, info};

const DEFAULT_CHUNK_SIZE: u64 = 1024 * 1024;
const MAX_CHUNK_SIZE: u64 = 8 * 1024 * 1024;

#[derive(Parser)]
#[command(name = "meshmind", version, about = "MeshMind P2P model distribution prototype")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Serve files from a local directory to connected peers.
    Serve {
        #[arg(long, default_value = "0.0.0.0:7000")]
        bind: String,
        #[arg(long, default_value = "./store")]
        root: PathBuf,
    },
    /// Download a file in chunks from a peer.
    Fetch {
        #[arg(long)]
        peer: String,
        #[arg(long)]
        name: String,
        #[arg(long, default_value = "./downloads")]
        out_dir: PathBuf,
        #[arg(long, default_value_t = DEFAULT_CHUNK_SIZE)]
        chunk_size: u64,
    },
}

#[tokio::main]
async fn main() {
    // When launched by double-clicking on Windows, there are no CLI arguments.
    // Show help and wait so the console does not disappear immediately.
    if std::env::args_os().len() == 1 {
        let mut command = Cli::command();
        let _ = command.print_help();
        println!("\n\nMeshMind is a command-line tool. Run it from PowerShell with a command.");
        #[cfg(windows)]
        pause_for_user();
        return;
    }

    if let Err(error) = run().await {
        eprintln!("\nMeshMind failed: {error:#}");
        eprintln!("\nTip: run meshmind.exe --help to see available commands.");
        #[cfg(windows)]
        pause_for_user();
        std::process::exit(1);
    }
}

async fn run() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(std::env::var("RUST_LOG").unwrap_or_else(|_| "info".into()))
        .init();
    match Cli::parse().command {
        Command::Serve { bind, root } => serve(&bind, &root).await,
        Command::Fetch { peer, name, out_dir, chunk_size } => {
            fetch(&peer, &name, &out_dir, chunk_size).await
        }
    }
}

#[cfg(windows)]
fn pause_for_user() {
    use std::io::{self, Write};
    print!("Press Enter to close this window...");
    let _ = io::stdout().flush();
    let mut input = String::new();
    let _ = io::stdin().read_line(&mut input);
}

async fn serve(bind: &str, root: &Path) -> Result<()> {
    fs::create_dir_all(root).await.with_context(|| format!("create store {}", root.display()))?;
    let root = fs::canonicalize(root).await?;
    let listener = TcpListener::bind(bind).await.with_context(|| format!("bind {bind}"))?;
    info!(address = %listener.local_addr()?, root = %root.display(), "MeshMind node listening");
    loop {
        let (stream, addr) = listener.accept().await?;
        let root = root.clone();
        tokio::spawn(async move {
            if let Err(e) = handle_peer(stream, &root).await {
                error!(peer = %addr, error = %e, "peer request failed");
            }
        });
    }
}

async fn handle_peer(stream: TcpStream, root: &Path) -> Result<()> {
    let (read_half, mut writer) = stream.into_split();
    let mut reader = BufReader::new(read_half);
    let mut line = String::new();
    let _ = tokio::time::timeout(std::time::Duration::from_secs(15), reader.read_line(&mut line)).await??;
    if line.len() > 1024 {
        bail!("request too long");
    }
    let parts: Vec<&str> = line.trim_end().split_ascii_whitespace().collect();
    match parts.as_slice() {
        ["STAT", name] => {
            let path = safe_file_path(root, name)?;
            let meta = fs::metadata(path).await.context("file not found")?;
            if !meta.is_file() {
                bail!("not a regular file");
            }
            writer.write_all(format!("OK {}\n", meta.len()).as_bytes()).await?;
        }
        ["GET", name, offset, length] => {
            let path = safe_file_path(root, name)?;
            let offset: u64 = offset.parse().context("invalid offset")?;
            let length: u64 = length.parse().context("invalid length")?;
            if length == 0 || length > MAX_CHUNK_SIZE {
                bail!("chunk length must be 1..=8 MiB");
            }
            let mut file = File::open(path).await.context("file not found")?;
            let size = file.metadata().await?.len();
            if offset > size || length > size.saturating_sub(offset) {
                bail!("requested range is outside file");
            }
            file.seek(std::io::SeekFrom::Start(offset)).await?;
            writer.write_all(format!("OK {length}\n").as_bytes()).await?;
            let mut remaining = length;
            let mut buf = vec![0u8; 64 * 1024];
            while remaining > 0 {
                let take = remaining.min(buf.len() as u64) as usize;
                file.read_exact(&mut buf[..take]).await?;
                writer.write_all(&buf[..take]).await?;
                remaining -= take as u64;
            }
        }
        _ => {
            writer.write_all(b"ERR invalid request\n").await?;
        }
    }
    writer.shutdown().await?;
    Ok(())
}

fn safe_file_path(root: &Path, name: &str) -> Result<PathBuf> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.contains(':')
        || name.chars().any(char::is_control)
    {
        bail!("only simple file names are allowed");
    }
    Ok(root.join(name))
}

async fn fetch(peer: &str, name: &str, out_dir: &Path, chunk_size: u64) -> Result<()> {
    safe_file_path(Path::new("."), name)?;
    if chunk_size == 0 || chunk_size > MAX_CHUNK_SIZE {
        bail!("chunk-size must be 1..=8 MiB");
    }
    let size = request_size(peer, name).await?;
    fs::create_dir_all(out_dir).await?;
    let final_path = out_dir.join(name);
    let part_path = out_dir.join(format!("{name}.part"));
    let mut output = File::create(&part_path).await?;
    let mut offset = 0u64;
    while offset < size {
        let length = chunk_size.min(size - offset);
        let bytes = request_chunk(peer, name, offset, length).await?;
        if bytes.len() as u64 != length {
            bail!("peer returned incomplete chunk at offset {offset}");
        }
        let digest = Sha256::digest(&bytes);
        info!(
            offset,
            length,
            sha256 = %hex_digest(&digest),
            "received chunk digest (not authenticity verification)"
        );
        output.write_all(&bytes).await?;
        offset += length;
        info!(progress_percent = (offset as f64 / size.max(1) as f64) * 100.0, "download progress");
    }
    output.flush().await?;
    output.sync_all().await?;
    drop(output);
    fs::rename(&part_path, &final_path)
        .await
        .with_context(|| format!("finalize download to {}", final_path.display()))?;
    info!(path = %final_path.display(), bytes = size, "download complete");
    Ok(())
}

async fn request_size(peer: &str, name: &str) -> Result<u64> {
    let mut stream = TcpStream::connect(peer).await.with_context(|| format!("connect to {peer}"))?;
    stream.write_all(format!("STAT {name}\n").as_bytes()).await?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).await?;
    parse_ok_number(&line)
}

async fn request_chunk(peer: &str, name: &str, offset: u64, length: u64) -> Result<Vec<u8>> {
    let mut stream = TcpStream::connect(peer).await.with_context(|| format!("connect to {peer}"))?;
    stream.write_all(format!("GET {name} {offset} {length}\n").as_bytes()).await?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).await?;
    let declared = parse_ok_number(&line)?;
    if declared != length {
        bail!("peer declared {declared} bytes; expected {length}");
    }
    let mut bytes = vec![0; length as usize];
    reader.read_exact(&mut bytes).await.context("peer disconnected during chunk")?;
    Ok(bytes)
}

fn parse_ok_number(line: &str) -> Result<u64> {
    let parts: Vec<&str> = line.trim().split_ascii_whitespace().collect();
    match parts.as_slice() {
        ["OK", n] => Ok(n.parse().context("invalid numeric response")?),
        ["ERR", message] => bail!("peer error: {message}"),
        _ => bail!("invalid peer response"),
    }
}

fn hex_digest(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_path_traversal() {
        assert!(safe_file_path(Path::new("/tmp"), "../secret").is_err());
        assert!(safe_file_path(Path::new("/tmp"), "sub/file").is_err());
        assert!(safe_file_path(Path::new("/tmp"), "sub\\file").is_err());
    }

    #[test]
    fn accepts_simple_filename() {
        assert_eq!(
            safe_file_path(Path::new("/tmp/store"), "model.gguf").unwrap(),
            PathBuf::from("/tmp/store/model.gguf")
        );
    }

    #[test]
    fn parses_stat_response() {
        assert_eq!(parse_ok_number("OK 1024\n").unwrap(), 1024);
        assert!(parse_ok_number("ERR missing\n").is_err());
    }
}
