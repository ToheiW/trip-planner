# Custom Svelte DOM Canvas instead of Svelte Flow

Build the **Canvas** directly in Svelte using CSS `translate3d`/`scale` transforms, a zoom-tracked CSS dot grid, and Pointer Events rather than adopting Svelte Flow (`@xyflow/svelte`) or a Canvas/WebGL engine.

## Considered Options

- **Svelte Flow (`@xyflow/svelte`)**: Ships built-in pan/zoom, dot grid, and node resizing, but is architected for node-and-edge graphs. Our **Canvas** has zero edges, uses recursive nested auto-layout **Groups** (which native CSS Flexbox/Grid handles effortlessly in DOM but require brittle manual bounding-box math and parent-before-child array ordering in XYFlow), and fights library pointer capture when dragging a **Card** across panes into the **Schedule** drawer.
- **HTML5 Canvas / WebGL (Konva, PixiJS) or `tldraw`**: Solves 10,000-node rendering scale we do not need (typical trips hold ~15–150 **Cards**) while sacrificing native DOM benefits (clickable URLs, crisp macOS text, inline editing, Tailwind styling) or requiring React.

## Consequences

We own ~300–400 lines of pan/zoom, drag, and resize code directly, gaining a single Svelte state source of truth backed by SQLite, native CSS auto-sizing and reflow for nested **Groups** (including manually resized **Cards**), clean cross-pane drag-to-schedule pointer handling, and tuned macOS trackpad pan/pinch-zoom behavior.
