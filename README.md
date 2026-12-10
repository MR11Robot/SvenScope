# SvenScope

SvenScope is a small, cross-platform terminal application for tracking **Sven Co-op** and other Source/GoldSrc game servers over the A2S query protocol.

It provides a simple menu for saving servers, viewing saved addresses, deleting entries, and querying server information and the current player list.

## Features

- Add servers by IP address or `IP:PORT`
- Use port `27015` by default
- List and delete saved servers
- Query server name, map, ping, player count, and maximum players
- List online player names and connection durations
- Support Source server info responses and obsolete GoldSrc info responses
- Handle A2S challenge packets
- Store server entries locally in `servers.json`
- Provide Windows and Linux release builds

## Query information

SvenScope sends A2S UDP queries directly to each configured server. It displays:

| Field | Description |
| --- | --- |
| Server | Saved host and UDP port |
| Name | Server name returned by the A2S info query |
| Map | Current map name |
| Ping | Time taken to receive the server info response |
| Players | Number of players currently returned by the A2S player query |
| Maximum players | Server capacity reported by the A2S info response |

If a server does not respond within 3 seconds, SvenScope reports a timeout.

## Requirements

- Windows or Linux
- Rust stable toolchain, if building from source
- UDP access to the target game server
- Access to outbound port `27015` or the server's configured query port

No database or additional runtime services are required.

## Installation

### Download a release

Download the appropriate artifact from the [GitHub Releases](https://github.com/MR11Robot/SvenScope/releases) page:

- `SvenScope-windows.exe`
- `SvenScope-linux`

Keep the executable in a folder where it has permission to create `servers.json`.

### Build from source

```powershell
git clone https://github.com/MR11Robot/SvenScope.git
cd SvenScope
cargo build --release
```

The native executable is generated in:

```text
target\release\svenscope.exe
```

On Linux, the executable is generated in:

```text
target/release/svenscope
```

You can also run it directly from source:

```powershell
cargo run
```

## Usage

Start SvenScope and choose an option from the terminal menu:

```text
1. Add new server
2. List saved servers
3. Delete server
4. Start tracking
5. Exit
```

### Add a server

Enter either:

```text
192.0.2.10
```

SvenScope then prompts for a port and defaults to `27015`.

Or include the port in the same line:

```text
192.0.2.10:27015
```

Hostnames may also be used instead of IP addresses if DNS resolution is available.

### Track servers

Choose **Start tracking** to query every saved server once. SvenScope displays the server details and player list, then waits for Enter before returning to the menu.

### Delete a server

Choose **Delete server**, enter the displayed server number, or enter `0` to cancel.

## Server storage

Server entries are stored in `servers.json` in the application's current working directory.

The file uses PascalCase field names for compatibility with a previous C# implementation:

```json
[
  {
    "Host": "192.0.2.10",
    "Port": 27015
  }
]
```

If the file does not exist or cannot be parsed, SvenScope starts with an empty server list.

## How it works

SvenScope implements the A2S query exchange with UDP sockets:

- `A2S_INFO` retrieves server name, map, protocol format, and capacity
- `A2S_PLAYER` retrieves player names, scores, and connection durations
- Challenge responses (`A2S_CHALLENGE`) are replayed with the returned challenge value
- Responses are parsed as Source or GoldSrc data

The implementation has no external network service dependency; the only dependencies are `serde` and `serde_json` for JSON storage.

## Releases

The GitHub Actions release workflow builds and publishes:

- Linux: `x86_64-unknown-linux-gnu`
- Windows: `x86_64-pc-windows-msvc`

A release is created when a tag matching `v*` is pushed. The workflow can also be started manually.

## Development

```powershell
cargo fmt --check
cargo test
cargo build
cargo run
```

The project source is located in [`src/main.rs`](src/main.rs).
