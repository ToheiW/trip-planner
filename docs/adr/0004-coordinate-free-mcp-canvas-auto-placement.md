# Coordinate-free MCP Canvas API with conservative Rust auto-placement

Omit raw `(pos_x, pos_y)` coordinates and pixel dimensions (`width`, `image_height`, `wrap_width`) from MCP tools, encourage organizing **Cards** inside auto-layout **Groups**, compute non-overlapping positions for new root-level items purely in Rust via a conservative footprint estimator, and never silently reposition existing root **Groups** or ungrouped **Cards**.

## Considered Options

- **Expose optional `(pos_x, pos_y)` and pixel sizes to AI**: Gives AI full spatial control, but LLMs reliably misestimate pixel footprints and stack **Cards** or **Groups** on top of existing items.
- **Persist measured DOM bounding boxes from Svelte (`ResizeObserver`) into SQLite**: Yields tighter packing around existing user items, at the cost of a schema migration, continuous frontend write traffic, and still requiring a Rust estimator whenever the desktop app is closed or AI creates multiple items sequentially.
- **Auto-shift neighboring user items when an existing Group grows**: Prevents vertical overlap if AI appends many **Cards** to a user-placed **Group** stacked above another item, but violates user ownership of manual free-form **Canvas** arrangements.

## Consequences

The user retains 100% free-form dragging and resizing in the desktop app while AI never overlaps newly placed items or scrambles existing manual positions. Because top-level **Groups** auto-expand horizontally up to their `wrap_width` (or `600px` default CSS max-width) as **Cards** are added, the Rust estimator reserves each top-level **Group**'s full wrap width at creation time—trading modest extra whitespace on the **Canvas** for guaranteed overlap-free placement even when empty **Groups** are populated later or while the desktop app is closed.
