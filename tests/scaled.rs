//! The power-of-ten check must not fire on ordinary changes.
use prova::explain::{scaled, Cause};
use soroban_env_host::xdr::ScVal;

#[test]
fn only_whole_powers_of_ten_count() {
    let n = |v: u64| ScVal::U64(v);
    assert_eq!(scaled(&n(59_141), &n(591_419_160_821)), Some(Cause::Scaled { zeros: 7, larger: true }));
    assert_eq!(scaled(&n(591_419_160_821), &n(59_141)), Some(Cause::Scaled { zeros: 7, larger: false }));
    assert_eq!(scaled(&n(59_141), &n(591_410)), None, "one zero is too weak a sign");
    assert_eq!(scaled(&n(59_141), &n(62_000)), None);
    assert_eq!(scaled(&n(1), &n(100)), None, "small numbers get there by chance");
    assert_eq!(scaled(&n(0), &n(100_000)), None);
}
