# 01: Booking confirmations and QR code attachments in exported Itinerary

**Status:** needs-triage

**Summary:** Allow uploading and attaching booking confirmations and QR codes (e.g., attraction tickets, train/flight passes, hotel vouchers) to **Cards** and/or **Schedule Entries**, persisted locally in the **Vault**, and included in the exported **Itinerary** (HTML/PDF) for easy offline access during the **Trip**.

## Context

- Requested as a follow-up feature so travelers can keep confirmation proof and scannable QR codes alongside their scheduled stops and carry them inside the exported **Itinerary**.

## Open questions to resolve before implementation

- Where do booking attachments live — on **Cards**, on individual **Schedule Entries** (important when a **Card** is reused across multiple days), or both?
- Which file formats should be supported (images/screenshots, QR codes, PDFs, optional confirmation reference numbers), and how should they be stored and garbage-collected inside the **Vault**?
- How should confirmations and QR codes render in the exported **Itinerary** (inline under the entry vs. a dedicated tickets/confirmations section, sizing for reliable phone scanning and printing)?
- Should including booking confirmations/QR codes in the exported **Itinerary** be controlled by an export toggle (so users can share a clean **Itinerary** without exposing private booking codes)?
- Should attaching a confirmation tie into a future booked/confirmed status alongside **Prices**?

## Comments

- Saved as a future feature ticket during budgeting design.
