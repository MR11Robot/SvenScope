use serde::{Deserialize, Serialize};
use std::error::Error;
use std::fs;
use std::io::{self, Write};
use std::net::UdpSocket;
use std::path::PathBuf;
use std::thread::sleep;
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(3);
const DOUBLE_LINE: &str = "═══════════════════════════════════════";
const SINGLE_LINE: &str = "───────────────────────────────────────";

type Res<T> = Result<T, Box<dyn Error>>;

#[derive(Serialize, Deserialize, Clone, PartialEq)]
struct ServerInfo {
    // PascalCase names keep compatibility with the servers.json written by the C# version
    #[serde(rename = "Host")]
    host: String,
    #[serde(rename = "Port")]
    port: u16,
}

struct A2sInfo {
    server_name: String,
    map_name: String,
    max_players: u8,
    ping_ms: u128,
}

struct A2sPlayer {
    name: String,
    duration: f32,
}

// ---------- small byte reader ----------

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8], pos: usize) -> Self {
        Self { data, pos }
    }

    fn u8(&mut self) -> Res<u8> {
        let b = *self.data.get(self.pos).ok_or("unexpected end of packet")?;
        self.pos += 1;
        Ok(b)
    }

    fn skip(&mut self, n: usize) -> Res<()> {
        if self.pos + n > self.data.len() {
            return Err("unexpected end of packet".into());
        }
        self.pos += n;
        Ok(())
    }

    fn f32(&mut self) -> Res<f32> {
        let bytes = self
            .data
            .get(self.pos..self.pos + 4)
            .ok_or("unexpected end of packet")?;
        self.pos += 4;
        Ok(f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn string(&mut self) -> String {
        let start = self.pos;
        while self.pos < self.data.len() && self.data[self.pos] != 0 {
            self.pos += 1;
        }
        let s = String::from_utf8_lossy(&self.data[start..self.pos]).into_owned();
        self.pos += 1; // skip the null terminator
        s
    }
}

// ---------- storage ----------

// Stored in the user data folder so it is always writable,
// no matter where the exe is launched from.
fn servers_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("SvenScope");
    let _ = fs::create_dir_all(&dir);
    dir.join("servers.json")
}

fn load_servers() -> Vec<ServerInfo> {
    fs::read_to_string(servers_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_servers(servers: &[ServerInfo]) {
    let path = servers_path();
    match serde_json::to_string_pretty(servers) {
        Ok(json) => {
            if let Err(e) = fs::write(&path, json) {
                println!("\n  [X] Failed to save servers to {}: {e}", path.display());
            }
        }
        Err(e) => println!("\n  [X] Failed to serialize servers: {e}"),
    }
}

// ---------- console helpers ----------

fn clear() {
    print!("\x1B[2J\x1B[1;1H");
    let _ = io::stdout().flush();
}

fn read_line() -> String {
    let mut s = String::new();
    let _ = io::stdin().read_line(&mut s);
    s.trim().to_string()
}

fn prompt(text: &str) -> String {
    print!("{text}");
    let _ = io::stdout().flush();
    read_line()
}

fn pause() {
    println!("  Press Enter to return to menu...");
    let _ = io::stdin().read_line(&mut String::new());
}

fn header(title: &str) {
    println!("{DOUBLE_LINE}");
    println!("{title}");
    println!("{DOUBLE_LINE}\n");
}

fn fail_and_pause(msg: &str) {
    println!("\n  [!] {msg}\n");
    pause();
}

fn parse_port(s: &str) -> Option<u16> {
    s.parse::<u16>().ok().filter(|p| *p >= 1)
}

// ---------- menu actions ----------

fn add_server() {
    clear();
    header("            ADD NEW SERVER");
    let raw = prompt("  Enter server IP (or IP:PORT): ");

    if raw.is_empty() {
        return fail_and_pause("Server IP cannot be empty.");
    }

    let (host, port) = if let Some((h, p)) = raw.split_once(':') {
        let host = h.trim().to_string();
        if host.is_empty() {
            return fail_and_pause("Server IP cannot be empty.");
        }
        match parse_port(p.trim()) {
            Some(port) => (host, port),
            None => return fail_and_pause("Invalid port number. Must be between 1 and 65535."),
        }
    } else {
        let port_input = prompt("  Enter server port (default 27015): ");
        let port = if port_input.is_empty() {
            27015
        } else {
            match parse_port(&port_input) {
                Some(p) => p,
                None => return fail_and_pause("Invalid port number. Must be between 1 and 65535."),
            }
        };
        (raw, port)
    };

    let mut servers = load_servers();

    if servers.iter().any(|s| s.host == host && s.port == port) {
        return fail_and_pause(&format!("Server {host}:{port} already exists."));
    }

    servers.push(ServerInfo {
        host: host.clone(),
        port,
    });
    save_servers(&servers);

    println!("\n  [+] Server added: {host}:{port}\n");
    pause();
}

fn list_servers() {
    clear();
    let servers = load_servers();
    header("            SAVED SERVERS");

    if servers.is_empty() {
        println!("  [!] No servers added yet.\n");
        pause();
        return;
    }

    for (i, s) in servers.iter().enumerate() {
        println!("  {}. {}:{}", i + 1, s.host, s.port);
    }
    println!();
    pause();
}

fn delete_server() {
    clear();
    let mut servers = load_servers();
    header("            DELETE SERVER");

    if servers.is_empty() {
        println!("  [!] No servers added yet.\n");
        pause();
        return;
    }

    println!("  Saved servers:\n");
    for (i, s) in servers.iter().enumerate() {
        println!("  {}. {}:{}", i + 1, s.host, s.port);
    }

    let input = prompt("\n  Enter server number to delete (0 to cancel): ");
    if input.is_empty() {
        return fail_and_pause("Invalid input.");
    }

    let choice = match input.parse::<usize>() {
        Ok(c) if c <= servers.len() => c,
        _ => return fail_and_pause("Invalid server number."),
    };

    if choice == 0 {
        return fail_and_pause("Deletion cancelled.");
    }

    let removed = servers.remove(choice - 1);
    save_servers(&servers);

    println!("\n  [+] Server deleted: {}:{}\n", removed.host, removed.port);
    pause();
}

fn query_servers() {
    clear();
    let servers = load_servers();
    header("          SERVER TRACKING");

    if servers.is_empty() {
        println!("  [!] No servers found. Add one first!\n");
        pause();
        return;
    }

    for server in &servers {
        match query_one(server) {
            Ok((info, players)) => {
                println!("  Server: {}:{}", server.host, server.port);
                println!("  Name  : {}", info.server_name);
                println!("  Map   : {}", info.map_name);
                println!("  Ping  : {} ms", info.ping_ms);
                println!("  Players: {}/{}", players.len(), info.max_players);

                if players.is_empty() {
                    println!("    No players online.");
                } else {
                    println!();
                    for (i, p) in players.iter().enumerate() {
                        let name = if p.name.is_empty() { "(Unnamed)" } else { &p.name };
                        let secs = p.duration.max(0.0) as u64;
                        println!(
                            "    {:02}. {:<24} {:02}:{:02}",
                            i + 1,
                            name,
                            secs / 60,
                            secs % 60
                        );
                    }
                }
                println!("\n{SINGLE_LINE}\n");
            }
            Err(e) => {
                println!("  [X] {}:{}", server.host, server.port);
                if is_timeout(e.as_ref()) {
                    println!("      Timeout - Server not responding\n");
                } else {
                    println!("      Error: {e}\n");
                }
                println!("{SINGLE_LINE}\n");
            }
        }
    }

    println!("  [+] Query completed.\n");
    pause();
}

fn is_timeout(e: &(dyn Error + 'static)) -> bool {
    e.downcast_ref::<io::Error>()
        .map(|e| matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut))
        .unwrap_or(false)
}

// ---------- A2S protocol ----------

fn open_socket(host: &str, port: u16) -> Res<UdpSocket> {
    let sock = UdpSocket::bind("0.0.0.0:0")?;
    sock.set_read_timeout(Some(TIMEOUT))?;
    sock.connect((host, port))?;
    Ok(sock)
}

fn recv(sock: &UdpSocket) -> Res<Vec<u8>> {
    let mut buf = [0u8; 4096];
    let n = sock.recv(&mut buf)?;
    Ok(buf[..n].to_vec())
}

fn query_one(server: &ServerInfo) -> Res<(A2sInfo, Vec<A2sPlayer>)> {
    let info = query_info(&server.host, server.port)?;
    let players = query_players(&server.host, server.port)?;
    Ok((info, players))
}

fn query_info(host: &str, port: u16) -> Res<A2sInfo> {
    let sock = open_socket(host, port)?;
    let mut request = b"\xFF\xFF\xFF\xFFTSource Engine Query\0".to_vec();

    let start = Instant::now();
    sock.send(&request)?;
    let mut response = recv(&sock)?;
    let ping_ms = start.elapsed().as_millis();

    // Some servers answer with a challenge first
    if response.get(4) == Some(&0x41) {
        let challenge = response.get(5..9).ok_or("bad challenge packet")?.to_vec();
        request.extend_from_slice(&challenge);
        sock.send(&request)?;
        response = recv(&sock)?;
    }

    let mut info = parse_info(&response)?;
    info.ping_ms = ping_ms;
    Ok(info)
}

fn parse_info(data: &[u8]) -> Res<A2sInfo> {
    let kind = *data.get(4).ok_or("packet too short")?;
    let mut r = Reader::new(data, 5);

    match kind {
        // Source format
        0x49 => {
            r.skip(1)?; // protocol
            let server_name = r.string();
            let map_name = r.string();
            r.string(); // folder
            r.string(); // game
            r.skip(2)?; // app id
            r.u8()?; // players
            let max_players = r.u8()?;
            Ok(A2sInfo {
                server_name,
                map_name,
                max_players,
                ping_ms: 0,
            })
        }
        // Obsolete GoldSrc format
        0x6D => {
            r.string(); // address
            let server_name = r.string();
            let map_name = r.string();
            r.string(); // folder
            r.string(); // game
            r.u8()?; // players
            let max_players = r.u8()?;
            Ok(A2sInfo {
                server_name,
                map_name,
                max_players,
                ping_ms: 0,
            })
        }
        other => Err(format!("unexpected info response header 0x{other:02X}").into()),
    }
}

fn query_players(host: &str, port: u16) -> Res<Vec<A2sPlayer>> {
    let sock = open_socket(host, port)?;
    let request = [0xFF, 0xFF, 0xFF, 0xFF, 0x55, 0xFF, 0xFF, 0xFF, 0xFF];
    sock.send(&request)?;
    let mut response = recv(&sock)?;

    if response.get(4) == Some(&0x41) {
        let challenge = response.get(5..9).ok_or("bad challenge packet")?;
        let with_challenge = [
            0xFF, 0xFF, 0xFF, 0xFF, 0x55, challenge[0], challenge[1], challenge[2], challenge[3],
        ];
        sock.send(&with_challenge)?;
        response = recv(&sock)?;
    }

    parse_players(&response)
}

fn parse_players(data: &[u8]) -> Res<Vec<A2sPlayer>> {
    let mut r = Reader::new(data, 5);
    let count = r.u8()?;
    let mut players = Vec::with_capacity(count as usize);

    for _ in 0..count {
        r.skip(1)?; // index
        let name = r.string();
        r.skip(4)?; // score
        let duration = r.f32()?;
        players.push(A2sPlayer { name, duration });
    }

    Ok(players)
}

// ---------- main ----------

fn main() {
    loop {
        clear();
        header("       SVEN CO-OP SERVER TRACKER");
        println!("  1. Add new server");
        println!("  2. List saved servers");
        println!("  3. Delete server");
        println!("  4. Start tracking");
        println!("  5. Exit\n");

        match prompt("  Your choice: ").as_str() {
            "1" => add_server(),
            "2" => list_servers(),
            "3" => delete_server(),
            "4" => query_servers(),
            "5" => {
                clear();
                println!("\n  Exiting... Goodbye!\n");
                return;
            }
            _ => {
                println!("\n  [!] Invalid choice. Try again.");
                sleep(Duration::from_millis(1500));
            }
        }
    }
}