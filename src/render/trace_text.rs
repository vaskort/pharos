use crate::analyze::group_chains_by_owner;
use crate::remediation::RemediationStatus;
use crate::report::{ChainLinkReport, LockfileReport, LockfileStatus};
use colored::Colorize;

fn format_chain(chain: &[ChainLinkReport], package_name: &str, package_version: &str) {
    if chain.is_empty() {
        print!(
            "{:}@{:} (is a direct dependency)",
            package_name, package_version
        );

        return;
    }

    let package_name_requested_as = &chain[0].requested_as;
    println!(
        "{:}@{:} (requested as {:})",
        package_name, package_version, package_name_requested_as
    );

    for (i, dep) in chain.iter().enumerate() {
        if i + 1 < chain.len() {
            println!(
                "    -> {:}@{:} (requested as {:})",
                dep.name,
                dep.version,
                chain[i + 1].requested_as
            );
        } else {
            print!("    -> {:}@{:}", dep.name, dep.version,);
        }
    }

    println!();
}

pub(crate) fn print_lockfile_report(
    report: &LockfileReport,
    package_name: &str,
    package_version: &str,
) {
    println!(
        "\n{}",
        "════════════════════════════════════════════════════════════".cyan()
    );
    println!("{}", format!("📁 {}", report.path).cyan());
    println!(
        "{}",
        "════════════════════════════════════════════════════════════".cyan()
    );

    match report.status {
        LockfileStatus::Error => {
            if let Some(error) = &report.error {
                println!("  {}", format!("✗ {}", error).red());
            }

            return;
        }
        LockfileStatus::NotFound => {
            println!(
                "  {}",
                format!("Package {}@{} not found", package_name, package_version).red()
            );

            return;
        }
        LockfileStatus::Found => {}
    }

    println!(
        "  {}",
        format!("✓ Found {}@{}", package_name, package_version).green()
    );

    for group in group_chains_by_owner(&report.chains) {
        println!("\n Owner:");
        match &group.owner {
            Some(owner) => println!(
                "  {} from {}, requested as {}",
                owner.name, owner.dependency_type, owner.requested_as
            ),
            None => println!("  Not declared in package.json"),
        }

        for chain_index in group.chain_indexes {
            let chain = &report.chains[chain_index];
            println!("\n  {}", format!("── Chain {} ──", chain_index + 1).cyan());
            println!("  Locator: {}", chain.target_locator);
            print!("  ");
            format_chain(&chain.links, package_name, package_version);

            for warning in &chain.warnings {
                println!("  {}", format!("⚠ {}", warning).yellow());
            }

            if !chain.fix_path.is_empty() {
                let heading = match chain.remediation.status {
                    RemediationStatus::SemverVerified => "Verified remediation:",
                    RemediationStatus::Candidate => {
                        "Candidate path (not verified; pass --fixed to verify):"
                    }
                    RemediationStatus::Unavailable => "Remediation unavailable:",
                };
                println!("\n {}", heading);
                for step in &chain.fix_path {
                    println!("  {} >= {}", step.package, step.minimum_version);
                }
            }

            if let Some(action) = &chain.remediation.primary_action {
                println!(
                    "  {}",
                    format!(
                        "→ {}: {} {} → {}",
                        action.verification.label(),
                        action.package,
                        action.current_version.as_deref().unwrap_or("unknown"),
                        action.target_version
                    )
                    .green()
                    .bold()
                );
                for instruction in &action.instructions {
                    println!("    {}", instruction);
                }
                for alternative in &chain.remediation.alternatives {
                    println!(
                        "  Alternative ({}): {} {} → {}",
                        alternative.verification.label(),
                        alternative.kind.label(),
                        alternative.package,
                        alternative.target_version
                    );
                    for instruction in &alternative.instructions {
                        println!("    {}", instruction);
                    }
                }
            } else if chain.remediation.status == RemediationStatus::Unavailable {
                println!("  {}", "✗ No remediation available for this chain".red());
            }
        }
    }
}
