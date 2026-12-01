# Decisions

Why Kapellmeister is as it is, what was rejected, and what is undecided. One file per decision, `D<n>-<slug>.md`.

- Header: exactly `title`, `area` (search, model, ingestion, api, clients, architecture, process), `status` (`open`, `accepted`), `summary` (one line: the decision, or the question).
- Body: context, choice, rejected alternatives, why; for open ones the options or questions. Key decisions only, about 10 lines. How it works in detail goes to the [reference](../reference/).
- A changed decision is rewritten, keeping the old choice under *rejected*. A replaced one is folded into its successor and deleted. IDs are never reused, so gaps are deleted entries.
