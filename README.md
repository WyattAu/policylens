# policylens

**Status**: build-order step 1 complete; steps 2 to 4 pending. Read
[ARCHITECTURE.md](ARCHITECTURE.md).

A policy-document analyzer: ingests company policies (public scrape,
internal export), detects textual defects that weaken enforcement or
open loopholes, and emits ranked redline reports in which every finding
is verifiable against quoted source text in seconds.

Design decisions live in [docs/adr/README.md](docs/adr/README.md);
implementation starts only after the proposed ADRs are reviewed and
accepted.
