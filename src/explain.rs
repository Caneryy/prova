//! Turns a failed call into a reason a person can act on.
use crate::fork::Fork;
use serde::Serialize;
use soroban_env_host::xdr::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Cause {
    /// A stored value still has the old field set of a type the candidate changed.
    StoredShape {
        contract: String,
        entry: String,
        type_name: String,
        missing: Vec<String>,
        unexpected: Vec<String>,
    },
    /// The old code read this entry, and the new code has no key that could find it.
    LostEntry {
        contract: String,
        entry: String,
        key_type: String,
        case: String,
    },
    /// A stored value uses an enum case the candidate no longer has.
    RemovedCase {
        contract: String,
        entry: String,
        type_name: String,
        case: String,
    },
    /// Something called a function that the contract no longer has.
    MissingFunction {
        contract: String,
        function: String,
    },
    /// The contract returned one of its own error codes.
    ContractError {
        message: String,
    },
    /// The answer moved by a whole power of ten, which is what a wrong number of decimals does.
    Scaled {
        zeros: u32,
        larger: bool,
    },
    /// The new code no longer asks for a signature that the old code asked for.
    Unguarded {
        was: Vec<String>,
        anyone: bool,
    },
    /// The answer moved further than the user's own rule allows.
    Rule {
        rule: String,
    },
    Other {
        message: String,
    },
}

#[derive(Serialize, Clone, Debug)]
pub struct TypeChange {
    pub name: String,
    pub removed: Vec<String>,
    pub added: Vec<String>,
}

/// Field or case names, by type name.
pub type Names = BTreeMap<String, BTreeSet<String>>;

pub struct Types {
    pub structs: Names,
    pub enums: Names,
}

impl Types {
    pub fn read(wasm: &[u8]) -> Self {
        Types { structs: structs(wasm), enums: enums(wasm) }
    }
}

fn enums(wasm: &[u8]) -> Names {
    let spec = soroban_spec::read::from_wasm(wasm).unwrap_or_default();
    let case = |c: &ScSpecUdtUnionCaseV0| match c {
        ScSpecUdtUnionCaseV0::VoidV0(v) => v.name.to_string(),
        ScSpecUdtUnionCaseV0::TupleV0(t) => t.name.to_string(),
    };
    spec.iter()
        .filter_map(|e| match e {
            ScSpecEntry::UdtUnionV0(u) => Some((u.name.to_string(), u.cases.iter().map(case).collect())),
            _ => None,
        })
        .collect()
}

fn structs(wasm: &[u8]) -> Names {
    let spec = soroban_spec::read::from_wasm(wasm).unwrap_or_default();
    spec.into_iter()
        .filter_map(|e| match e {
            ScSpecEntry::UdtStructV0(s) => Some((s.name.to_string(), s.fields.iter().map(|f| f.name.to_string()).collect())),
            _ => None,
        })
        .collect()
}

pub fn type_changes(old: &Types, new: &Types) -> Vec<TypeChange> {
    let mut all = changes(&old.structs, &new.structs);
    all.extend(changes(&old.enums, &new.enums));
    all
}

fn changes(old: &Names, new: &Names) -> Vec<TypeChange> {
    old.iter()
        .filter_map(|(n, a)| {
            let b = new.get(n)?;
            (a != b).then(|| TypeChange { name: n.clone(), removed: a.difference(b).cloned().collect(), added: b.difference(a).cloned().collect() })
        })
        .collect()
}

/// Short, readable form of a storage key or value.
pub fn show(v: &ScVal) -> String {
    match v {
        ScVal::Symbol(s) => s.to_string(),
        ScVal::String(s) => format!("\"{}\"", **s),
        ScVal::Address(a) => a.to_string(),
        ScVal::Vec(Some(v)) => {
            let parts: Vec<_> = v.iter().map(show).collect();
            if matches!(v.first(), Some(ScVal::Symbol(_))) && parts.len() > 1 {
                format!("{}({})", parts[0], parts[1..].join(", "))
            } else {
                parts.join(", ")
            }
        }
        ScVal::Map(Some(m)) => format!("{{{}}}", m.iter().map(|e| format!("{}: {}", show(&e.key), show(&e.val))).collect::<Vec<_>>().join(", ")),
        ScVal::U32(n) => n.to_string(),
        ScVal::I32(n) => n.to_string(),
        ScVal::U64(n) => n.to_string(),
        ScVal::I64(n) => n.to_string(),
        ScVal::Bool(b) => b.to_string(),
        ScVal::Void => "none".into(),
        ScVal::U128(p) => (((p.hi as u128) << 64) | p.lo as u128).to_string(),
        ScVal::I128(p) => (((p.hi as i128) << 64) | p.lo as i128).to_string(),
        ScVal::Bytes(b) => format!("0x{}", hex::encode(b.as_slice())),
        ScVal::LedgerKeyContractInstance => "contract instance".into(),
        other => {
            let s = format!("{other:?}");
            if s.chars().count() > 80 {
                s.chars().take(80).collect::<String>() + "..."
            } else {
                s
            }
        }
    }
}

/// The enum a value belongs to in the old code, if that case is gone from every enum in the new code.
fn removed_case(v: &ScVal, old: &Types, new: &Types) -> Option<(String, String)> {
    let ScVal::Vec(Some(v)) = v else { return None };
    let Some(ScVal::Symbol(s)) = v.first() else { return None };
    let case = s.to_string();
    if new.enums.values().any(|c| c.contains(&case)) {
        return None;
    }
    old.enums.iter().find(|(_, c)| c.contains(&case)).map(|(n, _)| (n.clone(), case))
}

fn walk_cases(v: &ScVal, f: &mut impl FnMut(&ScVal)) {
    match v {
        ScVal::Map(Some(m)) => m.iter().for_each(|e| walk_cases(&e.val, f)),
        ScVal::Vec(Some(x)) => {
            f(v);
            x.iter().for_each(|e| walk_cases(e, f));
        }
        _ => {}
    }
}

fn walk(v: &ScVal, f: &mut impl FnMut(BTreeSet<String>)) {
    match v {
        ScVal::Map(Some(m)) => {
            let keys: Option<BTreeSet<_>> = m.iter().map(|e| if let ScVal::Symbol(s) = &e.key { Some(s.to_string()) } else { None }).collect();
            if let Some(k) = keys.filter(|k| !k.is_empty()) {
                f(k);
            }
            m.iter().for_each(|e| walk(&e.val, f));
        }
        ScVal::Vec(Some(x)) => x.iter().for_each(|e| walk(e, f)),
        _ => {}
    }
}

/// Entries of `target` among `keys` that the new code cannot find or cannot read.
pub fn stale_entries(fork: &Fork, target: &ScAddress, keys: &[LedgerKey], old: &Types, new: &Types) -> Vec<Cause> {
    let mut out: Vec<Cause> = vec![];
    for k in keys {
        let LedgerKey::ContractData(d) = k else { continue };
        if d.contract != *target {
            continue;
        }
        let Ok(Some((LedgerEntry { data: LedgerEntryData::ContractData(e), .. }, _))) = fork.get(k) else { continue };
        match &e.val {
            ScVal::ContractInstance(i) => {
                for s in i.storage.iter().flat_map(|m| m.iter()) {
                    check(target, &s.key, &s.val, old, new, &mut out);
                }
            }
            v => check(target, &e.key, v, old, new, &mut out),
        }
    }
    out
}

fn check(target: &ScAddress, key: &ScVal, val: &ScVal, old: &Types, new: &Types, out: &mut Vec<Cause>) {
    let (contract, entry) = (target.to_string(), show(key));
    let mut found = vec![];
    if let Some((key_type, case)) = removed_case(key, old, new) {
        found.push(Cause::LostEntry { contract: contract.clone(), entry: entry.clone(), key_type, case });
    } else {
        walk(val, &mut |have| {
            for (name, a) in &old.structs {
                let Some(b) = new.structs.get(name) else { continue };
                if a != b && have == *a {
                    found.push(Cause::StoredShape {
                        contract: contract.clone(),
                        entry: entry.clone(),
                        type_name: name.clone(),
                        missing: b.difference(a).cloned().collect(),
                        unexpected: a.difference(b).cloned().collect(),
                    });
                }
            }
        });
        walk_cases(val, &mut |v| {
            if let Some((type_name, case)) = removed_case(v, old, new) {
                found.push(Cause::RemovedCase { contract: contract.clone(), entry: entry.clone(), type_name, case });
            }
        });
    }
    for c in found {
        if !out.contains(&c) {
            out.push(c);
        }
    }
}

/// Reads the host's own diagnostic events. The innermost error is recorded first.
pub fn from_events(events: &[ContractEvent], fallback: &str) -> Cause {
    for e in events {
        let ContractEventBody::V0(b) = &e.body;
        if b.topics.first() != Some(&ScVal::Symbol("error".try_into().unwrap())) {
            continue;
        }
        let parts: Vec<&ScVal> = match &b.data {
            ScVal::Vec(Some(v)) => v.iter().collect(),
            v => vec![v],
        };
        let text = match parts.first() {
            Some(ScVal::String(s)) => s.to_string(),
            _ => continue,
        };
        if text.contains("non-existent contract function") {
            return Cause::MissingFunction {
                contract: e.contract_id.as_ref().map(|c| ScAddress::Contract(c.clone()).to_string()).unwrap_or_default(),
                function: parts.get(1).map(|v| show(v)).unwrap_or_default(),
            };
        }
        let code = match b.topics.get(1) {
            Some(ScVal::Error(ScError::Contract(n))) => return Cause::ContractError { message: format!("contract error #{n}") },
            Some(ScVal::Error(x)) => format!("{x:?}"),
            _ => String::new(),
        };
        return Cause::Other { message: format!("{text} {code}").trim().to_string() };
    }
    Cause::Other { message: fallback.to_string() }
}

/// Both answers are numbers and one is the other with zeros added or dropped.
pub fn scaled(before: &ScVal, after: &ScVal) -> Option<Cause> {
    let n = |v: &ScVal| match v {
        ScVal::I128(p) => Some(i128::from(p).unsigned_abs()),
        ScVal::U128(p) => Some(u128::from(p)),
        ScVal::U64(n) => Some(*n as u128),
        ScVal::I64(n) => Some(n.unsigned_abs() as u128),
        _ => None,
    };
    let (a, b) = (n(before)? as f64, n(after)? as f64);
    // Small numbers reach a power of ten by chance.
    if a < 1000.0 || b < 1000.0 {
        return None;
    }
    let power = (b / a).log10();
    let zeros = power.round();
    ((power - zeros).abs() < 0.002 && zeros.abs() >= 2.0).then_some(Cause::Scaled { zeros: zeros.abs() as u32, larger: zeros > 0.0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    const V1: &[u8] = include_bytes!("../fixtures/savings_v1.wasm");
    const V2: &[u8] = include_bytes!("../fixtures/savings_v2.wasm");
    const FIXED: &[u8] = include_bytes!("../fixtures/savings_v2_fixed.wasm");

    #[test]
    fn sees_the_added_field() {
        let c = type_changes(&Types::read(V1), &Types::read(V2));
        assert_eq!(c.len(), 1);
        assert_eq!((c[0].name.as_str(), c[0].added.as_slice(), c[0].removed.len()), ("Saver", &["tier".to_string()][..], 0));
    }

    #[test]
    fn a_renamed_key_loses_the_entry_but_a_kept_key_does_not() {
        let renamed = Types::read(include_bytes!("../fixtures/savings_v2_renamed.wasm"));
        let id: ScAddress = ScAddress::Contract(ContractId(Hash([1; 32])));
        let key = ScVal::Vec(Some(vec![ScVal::Symbol("Saver".try_into().unwrap()), ScVal::Address(id.clone())].try_into().unwrap()));
        let run = |new: &Types| {
            let mut out = vec![];
            check(&id, &key, &ScVal::U32(1), &Types::read(V1), new, &mut out);
            out
        };
        assert!(matches!(&run(&renamed)[..], [Cause::LostEntry { case, .. }] if case == "Saver"));
        assert!(run(&Types::read(FIXED)).is_empty());
    }

    #[test]
    fn same_code_has_no_type_changes() {
        assert!(type_changes(&Types::read(FIXED), &Types::read(FIXED)).is_empty());
    }

    #[test]
    fn missing_function_is_the_reason_even_when_wrapped() {
        let ev = |topics: Vec<ScVal>, data: Vec<ScVal>| ContractEvent {
            ext: ExtensionPoint::V0,
            contract_id: Some(ContractId(Hash([7; 32]))),
            type_: ContractEventType::Diagnostic,
            body: ContractEventBody::V0(ContractEventV0 { topics: topics.try_into().unwrap(), data: ScVal::Vec(Some(data.try_into().unwrap())) }),
        };
        let err = ScVal::Symbol("error".try_into().unwrap());
        let text = |s: &str| ScVal::String(ScString(s.try_into().unwrap()));
        let events = [
            ev(
                vec![err.clone(), ScVal::Error(ScError::WasmVm(ScErrorCode::MissingValue))],
                vec![text("trying to invoke non-existent contract function"), ScVal::Symbol("price".try_into().unwrap())],
            ),
            ev(vec![err, ScVal::Error(ScError::Contract(10))], vec![text("failing with contract error"), ScVal::U32(10)]),
        ];
        assert!(matches!(from_events(&events, "x"), Cause::MissingFunction { function, .. } if function == "price"));
    }
}
