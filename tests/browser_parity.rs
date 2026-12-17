use book_resale_calculator::{
    calculator::{Inputs, calculate},
    rates::RateData,
};
use serde::Deserialize;
use std::process::Command;
#[derive(Deserialize)]
struct Fixture {
    inputs: Inputs,
    summary: String,
}
#[test]
#[ignore = "requires Node.js; run explicitly in CI"]
fn native_matches_browser_calculations() {
    let output = Command::new("node")
        .arg("scripts/parity-fixtures.js")
        .output()
        .expect("Node.js is required for browser parity");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let fixtures: Vec<Fixture> = serde_json::from_slice(&output.stdout).unwrap();
    let rates = RateData::bundled();
    assert!(fixtures.len() >= 150);
    for (index, fixture) in fixtures.iter().enumerate() {
        assert_eq!(
            calculate(&fixture.inputs, &rates).summary(),
            fixture.summary,
            "fixture {index}: {:?}",
            fixture.inputs
        );
    }
}
