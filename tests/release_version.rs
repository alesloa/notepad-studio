// Windows Explorer reads the executable's VERSIONINFO, independently of
// the version shown by About. Keep both forms in sync with Cargo.
#[test]
fn windows_resource_matches_the_app_version() {
    let version = env!("CARGO_PKG_VERSION");
    let numeric = format!(
        "{},{},{},0",
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH")
    );
    let resource = include_str!("../assets/notepad-studio.rc");
    for field in ["FileVersion", "ProductVersion"] {
        let fixed = format!("{} {numeric}", field.to_ascii_uppercase());
        let displayed = format!("VALUE \"{field}\", \"{version}\"");
        for expected in [fixed, displayed] {
            assert!(
                resource.lines().any(|line| line.trim() == expected),
                "Missing {expected}"
            );
        }
    }
}

#[test]
fn current_release_notes_match_the_version_that_opens_them() {
    let notes = include_str!("../change.log");
    let headings: Vec<_> = notes
        .lines()
        .filter(|line| line.ends_with(" — current"))
        .collect();
    assert_eq!(
        headings,
        [concat!("v", env!("CARGO_PKG_VERSION"), " — current")]
    );
}
