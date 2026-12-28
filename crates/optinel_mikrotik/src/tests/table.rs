use super::*;

#[test]
fn columns_round_trip_independently_and_ignore_unknown_or_duplicate_fields() {
    let mut prefs = Columns::default();
    let ip = Section::Addresses;
    let defaults = prefs.get(ip);
    assert!(!defaults.is_empty());
    prefs.set(
        ip,
        &["address", "interface", "comment", "password", "address"],
    );
    assert_eq!(prefs.get(ip), ["address", "interface", "comment"]);
    assert_eq!(
        prefs.get(Section::Interfaces),
        Columns::default().get(Section::Interfaces)
    );
    let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let file = dir.join("columns.json");
    prefs.save(&file).unwrap();
    let mut back = Columns::load(&file).unwrap();
    assert_eq!(back.get(ip), prefs.get(ip));
    back.set(ip, &["bad"]);
    assert_eq!(back.get(ip), defaults);
    back.set(ip, &["network"]);
    back.reset(ip);
    assert_eq!(back.get(ip), defaults);
    std::fs::remove_file(file).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn traffic_counters_are_not_averaged_across_resets_or_renames() {
    let mut history = Traffic::default();
    let sample = |name: &str, n: &str| {
        Row::from_fields(
            Section::Interfaces,
            &[
                (".id", "*F"),
                ("name", name),
                ("rx-byte", n),
                ("tx-byte", n),
            ],
        )
    };
    let t = std::time::Instant::now();
    history.update(&[sample("wan", "700")], t);
    assert_eq!(history.rate("*F"), None);
    history.update(
        &[sample("wan", "1700")],
        t + std::time::Duration::from_secs(2),
    );
    assert_eq!(history.rate("*F"), Some((4000, 4000)));
    history.update(
        &[sample("wan", "40")],
        t + std::time::Duration::from_secs(3),
    );
    assert_eq!(history.rate("*F"), None);
    history.update(
        &[sample("lan", "41000")],
        t + std::time::Duration::from_secs(4),
    );
    assert_eq!(history.rate("*F"), None);
}
