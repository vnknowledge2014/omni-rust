# Upstream Rust AI & Automation Disclosure Policy (2026)

Reference playbook for `omni-rust-architect` topic `upstream-ai-policy-2026`.

## Non-Negotiable Rules

1. **Never Auto-Submit**:
   Every generated `UpstreamDraftV1` MUST keep `auto_submit_allowed: false` and `human_signoff_required: true`. Unattended automated issue or PR submission to `rust-lang/rust` or ecosystem maintainers is prohibited.

2. **Minimal Self-Contained Reproduction (MCVE)**:
   Delta-reduce compiler ICEs, miscompiles, and diagnostic regressions down to the smallest standalone Rust snippet that still reproduces cleanly on the reported toolchain.

3. **Exact Environment & Provenance**:
   Record exact `rustc -vV`, target triple, Edition, flags, original vs reduced line counts, and bisect regression commit SHA (if bisected).

4. **Transparent AI-Assistance Disclosure**:
   Explicitly disclose when automated reduction or drafting tools produced the draft report so maintainers can triage accurately.

5. **Human Accountability Gate**:
   A human engineer must read, re-run, verify, understand, and personally submit any upstream bug report or patch.
