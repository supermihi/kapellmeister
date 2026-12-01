---
title: "Web frontend: Svelte 5 and Ark UI, served by `km serve`"
area: clients
status: accepted
summary: A Svelte 5 single-page app with Ark UI, types generated from the spec, served from the API's origin.
---

**Context:** D24 plans a TypeScript frontend after the TUI. The app will likely grow into an expert system, so it needs good component libraries; much of it is written by agents.

**Choice:**
- Svelte 5, strict TypeScript, Vite without SvelteKit, Tailwind, Ark UI for stock widgets. Search field and result tree are our own. Deno as runtime and package manager.
- Types generated from the spec (openapi-typescript), client openapi-fetch.
- `km serve` serves the built app; in development Vite proxies `/api`.
- The display rules (`outline.rs`, credit helpers) are ported to TypeScript, with unit tests.
- The selection state is in the URL's query string.
- Desktop only for now.

**Rejected:** Solid 2 (stable only since November 2026, component libraries behind, most examples are 1.x); Solid 1 (a migration ahead); React (most components, but heaviest); SvelteKit (nothing to render on a server); CORS headers (not needed on one origin); the Rust display rules as WASM (heavier build and download); display rules in the server (against D30).

**Why:** Fast, stable API, well adopted; Ark UI has the same components for React and Solid, should we switch.
