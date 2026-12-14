# Example agents

Small agents to copy and change. Each one runs against a real site by default
and against the pages in [fixtures/](fixtures) in CI (`sh test.sh`).

| Agent | Surface | What it does |
| --- | --- | --- |
| [price-tracker](price-tracker) | Python | Records product prices and alerts when one drops below a target |
| [job-apply](job-apply) | Node | Fills a job application from your answers, stops before submitting |
| [research](research) | CLI | Searches the web and saves the top pages as markdown for an LLM |
| [export](https://github.com/shrimp-software/eoka/blob/main/examples/export.rs) | Rust | Signs in once, keeps the session and exports every page of a list to CSV |
