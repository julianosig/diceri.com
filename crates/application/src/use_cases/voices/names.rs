//! Which deployment names may appear in voice clone names.

/// Whether `deployment` may name voice clones. Clones are told apart by prefix alone
/// (`diceri-<deployment>-`, `diceri-account-<deployment>-`, `diceri-guest-<deployment>-`), so
/// a deployment called `guest-prod` would sweep the guest clones of `prod` as its own orphans
/// when both share a provider account. Such names are refused at startup.
#[must_use]
pub fn is_usable_deployment(deployment: &str) -> bool {
    ["account", "guest"]
        .iter()
        .all(|reserved| deployment != *reserved && !deployment.starts_with(&format!("{reserved}-")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_that_would_claim_other_deployments_clones_are_refused() {
        for usable in ["prod", "dev", "e2e", "prod-canary", "guestbook"] {
            assert!(is_usable_deployment(usable), "{usable}");
        }
        for reserved in ["guest", "guest-prod", "account", "account-dev"] {
            assert!(!is_usable_deployment(reserved), "{reserved}");
        }
    }
}
