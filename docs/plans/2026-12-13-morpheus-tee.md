# Morpheus TEE exception to local-only AI

## Why
Mail is processed only by models on this machine. Morpheus v7.0 adds hardware-attested
(TEE) providers: the owner's own consumer node (proxy-router) verifies a provider's Intel
TDX attestation before it opens a session for a model whose on-chain tags include `tee`,
and refuses the session if the check fails. Prompts sent through such a session are
unreadable to the provider. Morpheus's hosted API Gateway is not attested and stays refused.

## Facts from the node's source (Morpheus-Lumerin-Node v7.0.0)
- `GetAdapter`: a prompt with no `session_id` goes to the node's own models-config URL,
  unattested. RustyMail must always send a real session ID.
- Attestation runs in `tryOpenSession` only for `tee`-tagged models. The verifier is always
  configured in v7.0.0: empty `TEE_*` settings get defaults.
- The stake is computed by the node (`supply * pricePerSecond * duration / budget`); the
  caller only chooses the duration.
- Spending cap: a non-`admin` API user is an agent user whose MOR allowance the node checks
  and spends down on every session (`IsAllowanceEnough`, `DecreaseAllowance`). The owner sets
  and tops it up in the Morpheus app. `admin` is never capped, so RustyMail refuses it.
- With `PROXY_STORE_CHAT_CONTEXT` (default on) the node keeps prompts in its own storage on
  this machine.

## Rules RustyMail enforces before any mail leaves
1. `MORPHEUS_NODE_URL` is a loopback address (gate in `local_only.rs` and in the adapter).
2. `MORPHEUS_NODE_USER` is set and is not `admin`.
3. Node version (`GET /config`) is at least 7.0.0.
4. The model (`MORPHEUS_MODEL_ID`) is listed by `GET /blockchain/models` (all pages), not
   deleted, and tagged `tee`; checked before every request, failing closed.
5. A session is opened by RustyMail through `POST /blockchain/models/{id}/session`, then
   confirmed with `GET /blockchain/sessions/{id}`: same model, not closed, not expired.
   Reused until it nears its end; never a session RustyMail did not open.
6. The prompt is sent to `POST /v1/chat/completions` with that `session_id` header.

## Scope
The provider-manager path (chat, email assistant, search answers). Role-based model configs
(drafting, agent executor) keep their own per-provider code and stay local-only.

## Test-first steps
1. Gate: `ensure_local_type(Morpheus)` allowed only with a loopback `MORPHEUS_NODE_URL`.
2. Config validation: refuses non-loopback URL, missing or `admin` user, bad model ID.
3. Stub node tests, one per refusal: old node, untagged model, model not listed, session for
   another model, expired session; plus the happy path sends the session header.
4. Env wiring: provider starts from `MORPHEUS_NODE_PASSWORD` + `MORPHEUS_MODEL_ID`.
