# Single user-visible Vault with one SQLite database

Store all **Trips** in a single user-visible **Vault** directory (`~/TripVault/`, configurable later) containing one SQLite database (`trip_planner.db`) and per-trip asset folders (`assets/<trip-id>/`).

## Considered Options

- **macOS Application Support (`~/Library/Application Support/`)**: Follows platform convention and avoids home-directory clutter, but hides user-owned images and makes manual backup or inspection difficult.
- **One SQLite database per trip folder (`~/TripVault/<trip-slug>/trip.db`)**: Makes individual trip folders self-contained for copying, at the cost of slower cross-trip switching, connection lifecycle complexity, and schema migrations across multiple files.

## Consequences

Users can easily browse, sync, or back up `~/TripVault/` with standard macOS tools (Time Machine, iCloud Drive, rsync) while keeping fast single-database queries and atomic migrations. Changing the vault root path later only requires updating one configured directory pointer.
