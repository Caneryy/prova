//! Whole rehearsals on saved ledger data, so they need no network.
use prova::{fork::Fork, rehearse::*, report::*};

const SAVINGS: &str = include_str!("../fixtures/state/savings.json");
const POOL: &str = include_str!("../fixtures/state/mainnet-pool.json");

fn savings(new: &[u8]) -> Report {
    let call = ["GATT3QH4FSAQXI4SRB5LJTNECCGZLSAVPV7CWFMSL237ZJLR4T4KKZYZ", "GBY2JZTVMN3FNXC77F2544PFM65OOGOTXPDJ5YBENLXS5CMXC4ILUHEX"];
    let o = Options {
        id: "CA746VPEN3WF24DI7A4CFSCAGWDG4CTRSNMGCJJWOVL5GUEXL4WQQYLI".into(),
        new: new.to_vec(),
        call: call.iter().map(|a| format!("balance:{a}")).collect(),
        ..Default::default()
    };
    rehearse(&Fork::load(SAVINGS).unwrap(), &o, &|_| {}, &|_, _, _| {}).unwrap().0
}

#[test]
fn a_new_field_breaks_stored_savers() {
    let r = savings(include_bytes!("../fixtures/savings_v2.wasm"));
    assert_eq!(r.exit_code(), 1);
    let broken = r.findings.iter().find(|f| f.status == Status::Broken).unwrap();
    assert!(broken.cause.as_ref().unwrap().text().contains("it has no tier"));
}

#[test]
fn a_renamed_key_loses_data_without_failing() {
    let r = savings(include_bytes!("../fixtures/savings_v2_renamed.wasm"));
    assert_eq!((r.count(Status::Broken), r.exit_code()), (0, 1));
    assert!(r.findings.iter().any(|f| f.status == Status::Lost && f.before == "650000000" && f.after == "0"));
}

#[test]
fn converting_old_savers_holds() {
    let r = savings(include_bytes!("../fixtures/savings_v2_fixed.wasm"));
    assert_eq!(r.count(Status::Same), r.findings.len());
    assert_eq!(r.exit_code(), 0);
}

#[test]
fn the_mainnet_pool_breaks_its_token_and_not_itself() {
    let fork = Fork::load(POOL).unwrap();
    let pool = "CCTUJZLYFAW7ZNQD2SXMUZIHBUUJJICYRKWLZJ6SK6TGNAWNXOJIV6J7";
    let token = "CDTHJR27QWKAPCFTZWKP7GTX3RZO7HACVAC2KLCW2RENCMOCI35ORU5K";
    let o = Options {
        id: pool.into(),
        baseline: Some(uploaded(&fork, "06ad97dce3df3f7e3c9a9b7151e12bbac9cf68f2a070242c821516408f64b998").unwrap()),
        new: uploaded(&fork, "bbf1419542af6c6fb7c46ac02520966e78be5ff8b9ed796d3a3748bf31b35c30").unwrap(),
        assume: vec![(token.into(), uploaded(&fork, "b3bb5b1852aecbca42560a9f7cf237218ffa353a4997f58a609fb77aba10253e").unwrap())],
        dependent: vec![token.into()],
        ..Default::default()
    };
    let r = rehearse(&fork, &o, &|_| {}, &|_, _, _| {}).unwrap().0;
    let broken: Vec<_> = r.findings.iter().filter(|f| f.status == Status::Broken).collect();
    assert!(!broken.is_empty() && broken.iter().all(|f| f.contract == token));
}

#[test]
fn an_entry_missing_from_saved_data_is_an_error_and_not_a_break() {
    let o = Options {
        id: "CA746VPEN3WF24DI7A4CFSCAGWDG4CTRSNMGCJJWOVL5GUEXL4WQQYLI".into(),
        new: include_bytes!("../fixtures/savings_v2.wasm").to_vec(),
        call: vec!["balance:CCTUJZLYFAW7ZNQD2SXMUZIHBUUJJICYRKWLZJ6SK6TGNAWNXOJIV6J7".into()],
        ..Default::default()
    };
    assert!(rehearse(&Fork::load(SAVINGS).unwrap(), &o, &|_| {}, &|_, _, _| {}).is_err());
}
