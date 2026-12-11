# Trip Budgeting, Single Trip Currency, and Finite Price Ranges

Model budgeting as a single configurable currency per **Trip** (defaulting to `CNY`), an optional single **Trip**-level **Budget** spending cap, and optional finite non-negative min–max **Prices** (`0 <= min <= max`, stored in uniform 1/100 integer minor units) on **Cards** and **Schedule Entries**, with linked **Schedule Entries** inheriting their **Card**'s **Price** unless overridden and standalone **Schedule Entries** gaining an optional **Category**.

## Considered Options

- **Multi-currency per Card/Schedule Entry (unconverted or with manual exchange rates)**: Lets users mix home and local currencies directly, but either fractures narrow **Section** and day totals into multi-currency lists (breaking single **Budget** comparisons) or requires maintaining manual exchange rates in an offline-first app.
- **Prices on Cards only (no standalone Schedule Entry pricing or linked overrides)**: Simpler schema, but prevents budgeting quick standalone logistics (**Schedule Entries** like taxis or rail tickets) and breaks when a reused **Card** has a different weekend rate, flash sale price, or zero incremental cost on subsequent days of a multi-day pass.
- **Categories on Cards only (standalone Schedule Entries always Uncategorized)**: Preserves the original **Card**-only **Category** boundary, but leaves standalone transport or meal entries stuck in `Uncategorized` and distorts the per-**Category** **Schedule** breakdown.
- **Open-ended ranges (`¥50+`), traveler multipliers, or separate booked/actual-paid ledgers**: Adds unbounded sums that cannot compare cleanly against a **Budget** cap, plus per-item multiplier and payment-state bookkeeping that slows down flexible early planning.
- **Currency-dependent decimal scaling in SQLite**: Matches ISO 4217 exponents (0 decimals for `JPY`, 2 for `CNY`/`USD`), but switching a **Trip**'s currency between `CNY` and `JPY` after entering amounts would silently shift stored values by 100x.

## Consequences

New and migrated **Trips** default to `CNY` (`¥`, with `JPY` disambiguated as `JP¥`/`JPY`), and changing a **Trip**'s currency relabels and reformats existing amounts without converting or rescaling them. Storing all monetary values in uniform 1/100 integer minor units avoids floating-point drift and guarantees lossless currency switches. Every priced item collapses `min == max` to an exact amount and `0–0` to `Free`, while unpriced items (`NULL`) stay distinct so **Section** and day totals omit empty sums and flag partial totals with an unpriced count. Deleting a **Category** clears `category_id` to `NULL` on both **Cards** and standalone **Schedule Entries**, and deleting a scheduled **Card** with `DetachEntries` copies its **Category** and effective **Price** (preserving any existing entry-level override) onto the detached standalone **Schedule Entry**.
