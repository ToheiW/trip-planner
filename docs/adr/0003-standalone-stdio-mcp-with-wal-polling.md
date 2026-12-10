# Standalone stdio MCP binary with SQLite WAL polling

Ship the MCP server as a standalone Rust `stdio` binary (`trip-planner-mcp`) in a Cargo workspace sharing a core **Vault** and **Itinerary** crate with the Tauri desktop app, opening the single SQLite **Vault** directly (ADR-0001) while the desktop app polls SQLite's `PRAGMA data_version` to live-refresh external commits.

## Considered Options

- **HTTP/SSE MCP server embedded inside the Tauri desktop app**: Allows direct in-process UI notifications and access to live DOM measurements, but forces users to keep the desktop app running whenever an AI works on a **Trip**, requires managing a localhost port and auth boundary, and couples MCP dependencies into the desktop binary.
- **Standalone `stdio` binary without desktop live refresh**: Simplifies the desktop app, but leaves the open **Canvas** and **Schedule** stale whenever the user collaborates side-by-side with an AI client.

## Consequences

AI clients (Claude Desktop, Claude Code, Cursor, Antigravity) can read and edit **Trips** whether the desktop app is open or closed, with no open network ports and full reuse of Rust **Vault** transactions and validation. Keeping **Vault** and **Itinerary** logic in a shared core crate prevents the MCP binary from pulling in Tauri/WebKit and keeps MCP/HTTP dependencies out of the desktop app. When the desktop app is open, `PRAGMA data_version` increments only on *other* processes' SQLite commits, enabling low-overhead live refresh that defers reloads during active drags or inline edits without false reloads on local saves.
