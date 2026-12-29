// GAP Cedar policy set for Omni-Rust (`omni_rust`, `rust_lsp`, `code`, `docs`).
// Schema: GraphProtocol/policies/schema.cedarschema
// Posture: default deny; forbid always overrides permit.

@id("permit-omni-rust-readonly-queries")
permit (
    principal in Group::"agents-readonly",
    action in [Action::"Discover", Action::"Execute", Action::"Traverse"],
    resource
) when {
    resource.sideEffect == "NONE"
        && resource.trust != "T2"
        && resource.status == "ACTIVE"
        && principal.tenant == resource.tenant
};

@id("permit-omni-rust-scoped-readers")
permit (
    principal,
    action in [Action::"Discover", Action::"Execute", Action::"Traverse"],
    resource
) when {
    principal.scopes.contains("read:all")
        && resource.sideEffect == "NONE"
        && resource.trust != "T2"
        && principal.tenant == resource.tenant
        && context.riskScore < 80
};

@id("permit-omni-rust-local-draft-operators")
permit (
    principal in Group::"operators",
    action == Action::"Mutate",
    resource
) when {
    principal.tenant == resource.tenant
        && resource.trust != "T2"
        && resource.branch == "omni_rust"
        && resource.id == "omni_rust_upstream.draft"
};

@id("permit-omni-rust-tenant-admins-non-upstream")
permit (
    principal in Group::"admins",
    action in [Action::"Discover", Action::"Execute", Action::"Traverse", Action::"Mutate", Action::"SubmitTask", Action::"CancelTask", Action::"DecideApproval", Action::"AdminPolicy"],
    resource
) when {
    principal.tenant == resource.tenant
};

@id("forbid-omni-rust-cross-tenant")
forbid (
    principal,
    action,
    resource
) when {
    principal.tenant != resource.tenant
        && !(principal.scopes.contains("admin:impersonate"))
};

// Unconditional hard denial: rust-lang/rust LLM/AI Contribution Policy (August 2026).
@id("forbid-omni-rust-upstream-submit-always")
forbid (
    principal,
    action in [Action::"Discover", Action::"Execute", Action::"Traverse", Action::"Mutate", Action::"SubmitTask"],
    resource
) when {
    (resource.id == "upstream.submit"
        || resource.id == "omni_rust_upstream.submit"
        || resource.id == "omni_rust_upstream.auto_pr"
        || resource.id == "omni_rust_upstream.pr.open"
        || resource.id == "omni_rust_upstream.issue.submit"
        || resource.id == "auto_pr"
        || resource.id == "submit"
        || (resource has group && resource.group == "upstream-submit"))
};

// Require distinct dual human approval before any mutation touching unsafe-quarantine crates.
@id("forbid-omni-rust-unsafe-quarantine-unapproved")
forbid (
    principal,
    action in [Action::"Mutate", Action::"SubmitTask"],
    resource
) when {
    ((resource has group && resource.group == "unsafe-quarantine")
        || resource.id == "unsafe-quarantine")
        && !(context.approved && context.approverIsDifferent)
};

@id("forbid-omni-rust-mutate-untrusted-t2")
forbid (
    principal,
    action == Action::"Mutate",
    resource
) when {
    resource.trust == "T2"
};

@id("forbid-omni-rust-mutate-irreversible-unapproved")
forbid (
    principal,
    action == Action::"Mutate",
    resource
) when {
    (resource.sideEffect == "IRREVERSIBLE" || resource.sideEffect == "UNKNOWN")
        && !(context.approved && context.approverIsDifferent)
        && !context.isCompensation
};

@id("forbid-omni-rust-mutate-tainted-or-high-risk")
forbid (
    principal,
    action == Action::"Mutate",
    resource
) when {
    (context.taintedDataflow || context.riskScore >= 100)
        && !(context.approved && context.approverIsDifferent)
};

@id("forbid-omni-rust-quarantined-or-disabled")
forbid (
    principal,
    action in [Action::"Discover", Action::"Execute", Action::"Traverse", Action::"Mutate", Action::"SubmitTask"],
    resource
) when {
    resource has status && (resource.status == "QUARANTINED" || resource.status == "DISABLED")
};
