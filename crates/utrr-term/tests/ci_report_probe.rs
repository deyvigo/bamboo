//! Temporary probe for H0.3: this test fails on purpose to check how the CI reports a
//! failing test. It must never be merged.

#[test]
fn probe_failing_on_purpose() {
    assert_eq!(2 + 2, 5, "H0.3 probe: this failure is expected");
}
