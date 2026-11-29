# 02: Guarantee post-commit, best-effort asset cleanup and safe Trip asset creation

**What to build:** Deleting a **Card**, replacing a **Card**'s image, deleting a **Trip**, or creating a **Trip** never leaves a live **Card** pointing to a deleted image file on disk and never fails an already-committed **Vault** mutation due to a post-commit filesystem cleanup error.

**Blocked by:** 01: Modularize Vault internals with shared transaction helpers, busy timeout, and transactional migrations

Status: resolved

- [x] Deleting a **Card** checks whether its image path is still referenced by another **Card** inside the transaction and unlinks an unreferenced file strictly *after* SQLite commits, never before commit.
- [x] If a `delete_card` transaction fails or rolls back in SQLite, both the **Card** row and its image file on disk remain intact.
- [x] Replacing a **Card**'s image writes the new asset before the database transaction (cleaning up the new file best-effort if the transaction fails) and unlinks the previous unreferenced asset strictly post-commit.
- [x] Post-commit asset deletions in **Card** deletion, image replacement, and **Trip** deletion are best-effort: missing files or filesystem cleanup errors never cause an already-committed **Vault** mutation to return an error.
- [x] Creating a **Trip** prepares the per-**Trip** asset directory before committing the SQLite transaction (cleaning up the empty directory best-effort on rollback) while preserving the guarantee that the asset directory exists once **Trip** creation succeeds.
- [x] Public `VaultService` tests on temporary SQLite **Vaults** verify rollback preservation (using a real SQLite failure during `delete_card`), shared-image protection, best-effort post-commit cleanup when target files/directories are absent or obstructed, and `create_trip` directory creation/rollback behavior.

## Answer

Moved all unreferenced asset and Trip asset-directory deletions onto `PostCommitEffects` executed best-effort strictly after `tx.commit()` and lock release, wrote new image files and Trip asset directories pre-transaction with best-effort rollback cleanup on failure, and added public `VaultService` rollback and obstruction tests.

## Comments

Implemented in `8ddf30a` and merged into `feat/consolidate-vault-internals` at `7e2cee5`.
