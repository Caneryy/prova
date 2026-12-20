//! Whole rehearsals on saved ledger data, so they need no network.
use prova::{fork::Fork, plan::*, rehearse::*, report::*};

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

/// demo/v2-suggested is the broken version with Prova's own suggestion pasted in and its one gap filled.
#[test]
fn the_suggested_fix_holds() {
    let broken = savings(include_bytes!("../fixtures/savings_v2.wasm"));
    let pasted = include_str!("../demo/v2-suggested/src/suggested.rs");
    let body = broken.fixes[0].replace("todo!(\"choose a value for entries stored before this upgrade\")", "0").replace("fn load_saver", "pub fn load_saver");
    // cargo fmt lays the pasted file out again, so only the code is compared.
    let code = |t: &str| t.chars().filter(|c| !c.is_whitespace() && *c != ',').collect::<String>();
    assert!(code(pasted).ends_with(&code(&body)), "the pasted code is no longer what Prova suggests");
    let r = savings(include_bytes!("../fixtures/savings_v2_suggested.wasm"));
    assert_eq!((r.count(Status::Same), r.exit_code()), (r.findings.len(), 0));
}

type Step<'a> = (&'a str, Option<Vec<u8>>, Vec<u8>);

fn plan(state: &str, upgrades: Vec<Step>) -> PlanReport {
    let o = PlanOptions { upgrades: upgrades.into_iter().map(|(id, old, new)| Upgrade { id: id.into(), old, new }).collect(), ..Default::default() };
    rehearse_plan(&Fork::load(state).unwrap(), &o, &|_| {}, &|_, _, _| {}).unwrap()
}

const DEMO: &str = include_str!("../fixtures/state/demo-plan.json");
const DEMO_POOL: &str = "CDLDUCHY6YMK6PHDUUWXU3OKFEA6AT5YWOEYZSFNLY7JQDPX526EPJTX";
const DEMO_TOKEN: &str = "CABL4F4HG4MBCW6UW2QIEG3MJXFHKJ3E6VGPKVNJ5MBMVTD5RZQ72VEC";

#[test]
fn a_linked_pair_needs_one_transaction() {
    let (pool, token) = (include_bytes!("../fixtures/pool_v2.wasm").to_vec(), include_bytes!("../fixtures/token_v2.wasm").to_vec());
    let r = plan(DEMO, vec![(DEMO_POOL, None, pool), (DEMO_TOKEN, None, token)]);
    assert_eq!((r.answer, r.searched_all, r.exit_code()), (Answer::OneTransaction, true, 1));
    assert_eq!(r.stages[0].broken[0].function, "total_supply");
}

#[test]
fn the_pool_alone_breaks_nothing_it_can_see() {
    let r = plan(DEMO, vec![(DEMO_POOL, None, include_bytes!("../fixtures/pool_v2.wasm").to_vec())]);
    assert_eq!((r.answer, r.exit_code()), (Answer::AnyStep, 0));
}

#[test]
fn the_mainnet_plan_has_no_safe_order() {
    let fork = Fork::load(include_str!("../fixtures/state/mainnet-plan.json")).unwrap();
    let args = include_str!("../fixtures/state/mainnet-plan.args");
    let upgrades = args.split_whitespace().filter(|a| *a != "--step").map(|a| {
        let (id, c) = a.split_once('=').unwrap();
        let (old, new) = c.split_once("..").unwrap();
        (id, Some(uploaded(&fork, old).unwrap()), uploaded(&fork, new).unwrap())
    });
    let r = plan(include_str!("../fixtures/state/mainnet-plan.json"), upgrades.collect());
    assert_eq!((r.upgrades.len(), r.answer, r.searched_all), (11, Answer::OneTransaction, true));
    assert_eq!(r.stages.iter().map(|s| s.broken.len()).collect::<Vec<_>>(), [20, 18, 16, 14, 12, 10, 8, 6, 4, 2]);
}

#[test]
fn a_misread_reflector_price_fails_though_no_call_does() {
    let o = Options { id: "CCULPXUJ74ULOOM6WCKQCDHY5DPYOCGGMIWOXMK2ALE2PKYNL5A2UFZP".into(), new: include_bytes!("../fixtures/vault_v2.wasm").to_vec(), ..Default::default() };
    let r = rehearse(&Fork::load(include_str!("../fixtures/state/vault.json")).unwrap(), &o, &|_| {}, &|_, _, _| {}).unwrap().0;
    assert_eq!((r.count(Status::Broken), r.count(Status::Changed), r.exit_code()), (0, 1, 1));
    assert!(r.verdict().contains("power of ten"));
}

#[test]
fn an_upgrade_that_stops_asking_for_a_signature_fails() {
    let r = savings(include_bytes!("../fixtures/savings_v2_roles.wasm"));
    let opened: Vec<_> = r.findings.iter().filter(|f| f.status == Status::Opened).collect();
    assert_eq!((opened.len(), opened[0].function.as_str(), r.exit_code()), (1, "upgrade", 1));
    assert!(opened[0].cause.as_ref().unwrap().text().contains("anyone can call it"));
    assert_eq!((r.count(Status::Broken), r.count(Status::Lost)), (0, 0), "nothing else gives it away");
}

#[test]
fn a_version_that_keeps_its_signatures_is_not_accused() {
    let r = savings(include_bytes!("../fixtures/savings_v2_fixed.wasm"));
    assert_eq!(r.count(Status::Opened), 0);
    assert!(r.guarded.contains(&"upgrade".to_string()) && r.guarded.contains(&"save".to_string()));
}

#[test]
fn a_rule_holds_or_says_it_was_not_tested() {
    let run = |keep: &str| {
        let o = Options {
            id: "CA746VPEN3WF24DI7A4CFSCAGWDG4CTRSNMGCJJWOVL5GUEXL4WQQYLI".into(),
            new: include_bytes!("../fixtures/savings_v2_fixed.wasm").to_vec(),
            call: vec!["balance:GATT3QH4FSAQXI4SRB5LJTNECCGZLSAVPV7CWFMSL237ZJLR4T4KKZYZ".into()],
            keep: vec![keep.into()],
            ..Default::default()
        };
        rehearse(&Fork::load(SAVINGS).unwrap(), &o, &|_| {}, &|_, _, _| {}).unwrap().0
    };
    assert_eq!(run("balance").exit_code(), 0);
    let r = run("no_such_function=2%");
    assert_eq!((r.exit_code(), r.verdict().as_str()), (2, "A rule of yours was not tested"));
}

#[test]
fn a_token_learns_that_the_pool_it_calls_broke_it() {
    let fork = Fork::load(&std::fs::read_to_string("fixtures/state/mainnet-pool.json").unwrap()).unwrap();
    let pool: serde_json::Value = serde_json::from_str(&std::fs::read_to_string("site/data/pool.json").unwrap()).unwrap();
    let s = |v: &serde_json::Value| v.as_str().unwrap().to_string();
    let token = &pool["tokens"][0];
    let o = prova::watch::WatchOptions {
        id: s(&token["id"]),
        assume: vec![(s(&token["id"]), uploaded(&fork, &s(&token["old"])).unwrap())],
        changes: vec![prova::watch::parse_change(&format!("{}={}..{}", s(&pool["id"]), s(&pool["old"]), s(&pool["new"]))).unwrap()],
        ..Default::default()
    };
    let r = prova::watch::watch(&fork, &o, &|_| {}).unwrap();
    assert_eq!(r.exit_code(), 1);
    assert_eq!(r.changed[0].still, 2);
    assert!(r.dependencies.iter().any(|d| d.contract == s(&pool["id"]) && d.reached_by.contains(&"total_supply".to_string())));
}
