//! Turns a failed call into a reason a person can act on.
use crate::fork::Fork;
use serde::Serialize;
use soroban_sdk::xdr::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Cause {
    /// A stored value still has the old field set of a type the candidate changed.
    StoredShape { contract: String, entry: String, type_name: String, missing: Vec<String>, unexpected: Vec<String> },
    /// Something called a function that the contract no longer has.
    MissingFunction { contract: String, function: String },
    /// The contract returned one of its own error codes.
    ContractError { message: String },
    Other { message: String },
}

#[derive(Serialize, Clone, Debug)]
pub struct TypeChange {
    pub name: String,
    pub removed: Vec<String>,
    pub added: Vec<String>,
}

type Structs = BTreeMap<String, BTreeSet<String>>;

pub fn structs(wasm: &[u8]) -> Structs {
    let spec = soroban_spec::read::from_wasm(wasm).unwrap_or_default();
    spec.into_iter()
        .filter_map(|e| match e {
            ScSpecEntry::UdtStructV0(s) => Some((s.name.to_string(), s.fields.iter().map(|f| f.name.to_string()).collect())),
            _ => None,
        })
        .collect()
}

pub fn type_changes(old: &Structs, new: &Structs) -> Vec<TypeChange> {
    old.iter()
        .filter_map(|(n, a)| {
            let b = new.get(n)?;
            (a != b).then(|| TypeChange {
                name: n.clone(),
                removed: a.difference(b).cloned().collect(),
                added: b.difference(a).cloned().collect(),
            })
        })
        .collect()
}

/// Short, readable form of a storage key or value.
pub fn show(v: &ScVal) -> String {
    match v {
        ScVal::Symbol(s) => s.to_string(),
        ScVal::String(s) => format!("\"{}\"", s.to_string()),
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
        ScVal::LedgerKeyContractInstance => "contract instance".into(),
        other => {
            let s = format!("{other:?}");
            if s.chars().count() > 80 { s.chars().take(80).collect::<String>() + "..." } else { s }
        }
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

/// Entries of `target` among `keys` whose stored fields match the old type and not the new one.
pub fn stale_entries(fork: &Fork, target: &ScAddress, keys: &[LedgerKey], old: &Structs, new: &Structs) -> Vec<Cause> {
    let mut out: Vec<Cause> = vec![];
    let mut check = |entry: String, val: &ScVal| {
        walk(val, &mut |have| {
            for (name, a) in old {
                let Some(b) = new.get(name) else { continue };
                if a != b && have == *a {
                    let c = Cause::StoredShape {
                        contract: target.to_string(),
                        entry: entry.clone(),
                        type_name: name.clone(),
                        missing: b.difference(a).cloned().collect(),
                        unexpected: a.difference(b).cloned().collect(),
                    };
                    if !out.contains(&c) {
                        out.push(c);
                    }
                }
            }
        })
    };
    for k in keys {
        let LedgerKey::ContractData(d) = k else { continue };
        if d.contract != *target {
            continue;
        }
        let Ok(Some((LedgerEntry { data: LedgerEntryData::ContractData(e), .. }, _))) = fork.get(k) else { continue };
        match &e.val {
            ScVal::ContractInstance(i) => {
                for s in i.storage.iter().flat_map(|m| m.iter()) {
                    check(show(&s.key), &s.val);
                }
            }
            v => check(show(&e.key), v),
        }
    }
    out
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

#[cfg(test)]
mod tests {
    use super::*;

    const V1: &[u8] = include_bytes!("../fixtures/savings_v1.wasm");
    const V2: &[u8] = include_bytes!("../fixtures/savings_v2.wasm");
    const FIXED: &[u8] = include_bytes!("../fixtures/savings_v2_fixed.wasm");

    #[test]
    fn sees_the_added_field() {
        let c = type_changes(&structs(V1), &structs(V2));
        assert_eq!(c.len(), 1);
        assert_eq!((c[0].name.as_str(), c[0].added.as_slice(), c[0].removed.len()), ("Saver", &["tier".to_string()][..], 0));
    }

    #[test]
    fn same_code_has_no_type_changes() {
        assert!(type_changes(&structs(FIXED), &structs(FIXED)).is_empty());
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
            ev(vec![err.clone(), ScVal::Error(ScError::WasmVm(ScErrorCode::MissingValue))],
               vec![text("trying to invoke non-existent contract function"), ScVal::Symbol("price".try_into().unwrap())]),
            ev(vec![err, ScVal::Error(ScError::Contract(10))], vec![text("failing with contract error"), ScVal::U32(10)]),
        ];
        assert!(matches!(from_events(&events, "x"), Cause::MissingFunction { function, .. } if function == "price"));
    }
}
