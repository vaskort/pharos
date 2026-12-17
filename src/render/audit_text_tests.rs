use super::*;

fn advisory(fixed: Option<&str>, malicious: bool) -> VulnerabilityReport {
    VulnerabilityReport {
        id: "ID-1".to_string(),
        aliases: Vec::new(),
        summary: None,
        severity: None,
        fixed: fixed.map(str::to_string),
        malicious,
    }
}

fn package(fixed_range: Option<&str>) -> ReportPackage {
    ReportPackage {
        name: "pkg".to_string(),
        version: "1.0.0".to_string(),
        fixed_range: fixed_range.map(str::to_string),
    }
}

#[test]
fn describes_each_advisory_outcome() {
    assert_eq!(
        advisory_outcome(&advisory(Some("1.0.1"), false)),
        "fixed in 1.0.1"
    );
    assert_eq!(advisory_outcome(&advisory(None, false)), "no fix published");
    assert_eq!(
        advisory_outcome(&advisory(None, true)),
        "malicious package, remove it"
    );
}

#[test]
fn headline_prefers_removal_over_a_safe_range_for_malware() {
    let fixed = [advisory(Some("1.0.1"), false)];
    let unfixed = [advisory(None, false)];
    let malware = [advisory(Some("1.0.1"), false), advisory(None, true)];

    assert_eq!(
        headline_outcome(&package(Some(">=1.0.1")), &fixed),
        "safe: >=1.0.1"
    );
    assert_eq!(
        headline_outcome(&package(None), &unfixed),
        "no fix covering every advisory"
    );
    assert_eq!(
        headline_outcome(&package(None), &malware),
        "malicious package, remove it"
    );
}
