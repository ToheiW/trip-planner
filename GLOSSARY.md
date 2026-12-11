# Trip Planner

Visual, local-first trip planning that turns unstructured travel inspiration into a chronological itinerary.

## Language

**Vault**:
The local directory on the user's machine storing all **Trips** and their saved media.
_Avoid_: Workspace, repository, data folder

**Trip**:
A self-contained travel plan owning one **Canvas** and one **Schedule**.
_Avoid_: Project, board

**Canvas**:
The spatial workspace belonging to a **Trip**, where **Cards** and **Groups** are arranged for visual comparison.
_Avoid_: Board, viewport, graph

**Group**:
A labeled, color-coded container on a **Canvas** that automatically organizes **Cards** and optional nested sub-**Groups**.
_Avoid_: Frame, cluster, folder

**Card**:
A visual inspiration or logistics item placed on a **Canvas**, optionally assigned a **Category**.
_Avoid_: Node, pin, clip

**Category**:
A user-defined classification belonging to a **Trip** (at most one per **Card**) used to organize and filter **Cards** independently of **Groups**.
_Avoid_: Tag, label, type

**Schedule**:
The day-by-day chronological plan for a **Trip**, organized into days and **Sections**.
_Avoid_: Calendar, timeline, drawer

**Section**:
A named subdivision of a day within a **Schedule**; every day has a default All-Day **Section** and supports custom user-named **Sections**.
_Avoid_: Time slot, bucket, period

**Schedule Entry**:
A single placement in a day's **Section** of a **Schedule**, either linked to a **Card** (reusable across multiple **Sections** or days) or standalone.
_Avoid_: Schedule item, event, slot item

**Itinerary**:
The exported, shareable document generated from a **Trip**'s **Schedule** (and optionally its unscheduled **Cards**).
_Avoid_: Export, report, output
