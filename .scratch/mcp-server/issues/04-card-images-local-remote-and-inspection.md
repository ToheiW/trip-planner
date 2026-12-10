# 04: Card image inspection and local/remote image attachment via MCP

**What to build:** Enable multimodal AI assistants to inspect screenshots pasted onto the **Canvas** on demand via `get_card_image`, and allow attaching or replacing **Card** images (both via `attach_card_image` and inline during `create_cards` / `create_group`) from either a local file path or a validated direct remote `http(s)` `image_url`.

**Blocked by:** 01: Extract core Vault crate and build stdio MCP scaffold with Trip tools, 02: Coordinate-free Canvas auto-placement and Group/Card MCP tools

Status: resolved

- [x] `get_card_image` reads the saved image asset for a **Card** from the **Vault** and returns it as MCP `ImageContent` (base64 payload with accurate MIME type), returning a clear error if the **Card** has no image or does not exist.
- [x] `attach_card_image` attaches or replaces a **Card**'s image from either a local `image_path` or a remote `image_url` (rejecting inputs where neither or both are supplied), with optional `image_fit` (`fill` or `fit`), cleaning up orphaned previous assets post-commit via `VaultService`.
- [x] `create_cards` and `create_group` (for initial `cards`) also accept optional `image_path` or `image_url` on each **Card**, storing validated images into the **Trip**'s **Vault** asset directory cleanly and rolling back written files if a batch transaction fails.
- [x] Remote `image_url` downloading enforces `http://` or `https://` schemes only, request timeout, maximum download byte limit (e.g., 15 MiB), and real image-format verification on downloaded bytes so HTML error pages, login redirects, non-image payloads, and oversized responses fail with a clear validation error without mutating the **Vault**.
- [x] Automated tests using real temporary **Vaults** and a local in-process HTTP test server verify `get_card_image` round-trips, local file attachment, valid remote PNG/JPEG/WebP downloads, rejection of non-HTTP URLs / HTML responses / oversized payloads, and atomic cleanup on failed batches.

## Answer

Implemented `get_card_image` (returning MCP `ImageContent` with verified MIME type), `attach_card_image` (`image_path` xor `image_url` + optional `image_fit` with post-commit orphan cleanup), and inline `image_path` / `image_url` support in `create_cards` and recursive `create_group` batches with full atomic rollback. Hardened with a custom `ureq` `SafeIpResolver` SSRF guard across redirects (blocking loopback/private/link-local/CGNAT/mapped IPv6 in release builds), `image::ImageReader` decode limits against decompression bombs, local file/magic-byte validation, and Vault asset path traversal/symlink guards.

## Comments

Implemented and merged into `feat/mcp-server` at `18d123e`; review hardening merged at `4341eeb`.
