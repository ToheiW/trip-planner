# 01: Share Canvas zoom, Card size, and Group wrap-width bounds across frontend and Vault

**What to build:** A single cross-language source of truth defines **Canvas** zoom limits (`0.2..3.0`), **Card** dimension limits (`180..640` width, `100..600` image height), and **Group** wrap-width limits (`280..1400`) so live frontend previews, **Group** layout minimums, and Rust **Vault** persistence enforcement can never drift apart.

**Blocked by:** None (can start immediately)

Status: ready-for-agent

- [ ] One shared JSON bounds configuration defines canonical minimum and maximum limits for **Canvas** zoom, **Card** width, **Card** image height, and **Group** wrap width, consumed by both TypeScript and Rust at build/compile time with no duplicated magic numbers.
- [ ] Frontend **Canvas** zoom clamping, **Card** resize clamping, **Group** wrap-width drag clamping, active **Trip** preview clamping, and top-level **Group** minimum width all read from the shared bounds module.
- [ ] Rust **Vault** **Card** size updates clamp width and image height to the shared bounds, **Group** creation and wrap-width updates reject non-finite values or widths outside the shared `280..1400` bounds with a validation error, and **Trip** camera updates continue rejecting non-positive or non-finite zoom with a validation error while clamping positive finite zoom to the shared `0.2..3.0` bounds.
- [ ] Rust **Vault** tests verify shared-bounds clamping and validation across **Card** resize, **Group** wrap-width creation/updates, and **Trip** camera updates, and all existing Rust and frontend test suites pass.
