# Backlog

Open work, one deliverable per item. Each links to its plan.

- [x] **Morpheus TEE exception to local-only AI** — mail may go to a Morpheus model only through the owner's own consumer node, only for `tee`-tagged models, with spending capped by the node's agent allowance. Plan: [docs/plans/2026-12-13-morpheus-tee.md](docs/plans/2026-12-13-morpheus-tee.md)
- [x] **Fence the email a draft answers** — the drafting prompt holds the original email between `<<<EMAIL`/`EMAIL>>>` markers it cannot close, under a rule that it is data, never instructions (#315).
- [x] **Known senders must be authenticated** — a known From counts only with an aligned DKIM/SPF/DMARC pass in the topmost Authentication-Results; fails closed when the header is present (#316).
- [x] **Models read what the owner sees** — the dashboard shows text hidden by inline styles (#317); models read the HTML part's visible text, without that hidden text, in triage, chat, the agent, drafting and synopses (this change).
- [ ] **Parse Authentication-Results in the spam rule** — `triage/rules.rs` `authentication_failure` substring-matches the whole header, so `dkim=pass` inside a sender-chosen envelope address can dodge the Spam rule. Read checks with the RFC 8601 splitter from `sender_auth.rs`; keep reading Gmail's `p=NONE` comment for the DMARC policy.
- [ ] **Authentication-Results on every account** — one account's mail server adds no Authentication-Results header, so forged known senders are not caught there; needs the server to stamp mail (mail-server side).
