//! Who has to sign. Functions that nobody called lately are tried with made-up arguments, only to
//! learn whose signature the old code asks for and whether the new code still asks.
use crate::calls;
use crate::fork::{Call, Fork, Overrides};
use crate::report::{Finding, Status};
use crate::{explain, explain::Cause};
use soroban_env_host::xdr::*;
use std::{collections::BTreeSet, rc::Rc};

/// Addresses the contract keeps in its own instance, where admins and owners usually are.
pub fn stored_addresses(fork: &Fork, id: &ScAddress) -> Vec<ScAddress> {
    let key = crate::fork::instance_key(id);
    let Ok(Some((LedgerEntry { data: LedgerEntryData::ContractData(d), .. }, _))) = fork.get(&key) else { return vec![] };
    let ScVal::ContractInstance(ScContractInstance { storage: Some(map), .. }) = d.val else { return vec![] };
    let mut out = vec![];
    for e in map.iter() {
        if let ScVal::Address(a) = &e.val {
            if !out.contains(a) {
                out.push(a.clone());
            }
        }
    }
    out.truncate(4);
    out
}

/// A plain value of this type. `who` stands for every address and `code` for every 32 byte hash.
fn value(t: &ScSpecTypeDef, spec: &[ScSpecEntry], who: &ScAddress, code: &[u8; 32], depth: u32) -> Option<ScVal> {
    use ScSpecTypeDef as T;
    if depth > 4 {
        return None;
    }
    let sub = |t: &ScSpecTypeDef| value(t, spec, who, code, depth + 1);
    let list = |v: Option<Vec<ScVal>>| v?.try_into().ok().map(|v| ScVal::Vec(Some(ScVec(v))));
    Some(match t {
        T::Bool => ScVal::Bool(true),
        T::Void | T::Option(_) => ScVal::Void,
        T::U32 => ScVal::U32(1),
        T::I32 => ScVal::I32(1),
        T::U64 => ScVal::U64(1),
        T::I64 => ScVal::I64(1),
        T::Timepoint => ScVal::Timepoint(TimePoint(1)),
        T::Duration => ScVal::Duration(Duration(1)),
        T::U128 => ScVal::U128(UInt128Parts { hi: 0, lo: 1 }),
        T::I128 => ScVal::I128(Int128Parts { hi: 0, lo: 1 }),
        T::U256 => ScVal::U256(UInt256Parts { hi_hi: 0, hi_lo: 0, lo_hi: 0, lo_lo: 1 }),
        T::I256 => ScVal::I256(Int256Parts { hi_hi: 0, hi_lo: 0, lo_hi: 0, lo_lo: 1 }),
        T::Address | T::MuxedAddress => ScVal::Address(who.clone()),
        T::String => ScVal::String(ScString("prova".try_into().ok()?)),
        T::Symbol => ScVal::Symbol(ScSymbol("prova".try_into().ok()?)),
        T::Bytes => ScVal::Bytes(ScBytes(vec![1].try_into().ok()?)),
        T::BytesN(n) if n.n == 32 => ScVal::Bytes(ScBytes(code.to_vec().try_into().ok()?)),
        T::BytesN(n) => ScVal::Bytes(ScBytes(vec![1; n.n as usize].try_into().ok()?)),
        T::Vec(_) => ScVal::Vec(Some(ScVec::default())),
        T::Map(_) => ScVal::Map(Some(ScMap::default())),
        T::Tuple(x) => list(x.value_types.iter().map(sub).collect())?,
        T::Udt(u) => spec.iter().find_map(|e| match e {
            ScSpecEntry::UdtStructV0(s) if s.name == u.name => {
                let vals: Vec<_> = s.fields.iter().map(|f| sub(&f.type_)).collect::<Option<_>>()?;
                // Tuple structs name their fields 0, 1, 2.
                if s.fields.iter().all(|f| f.name.to_string().parse::<u32>().is_ok()) {
                    return list(Some(vals));
                }
                let mut m: Vec<_> =
                    s.fields.iter().zip(vals).map(|(f, val)| Some(ScMapEntry { key: ScVal::Symbol(f.name.to_string().as_str().try_into().ok()?), val })).collect::<Option<_>>()?;
                m.sort_by(|a, b| a.key.cmp(&b.key));
                Some(ScVal::Map(Some(ScMap(m.try_into().ok()?))))
            }
            ScSpecEntry::UdtUnionV0(x) if x.name == u.name => {
                let (name, types) = match x.cases.first()? {
                    ScSpecUdtUnionCaseV0::VoidV0(c) => (c.name.to_string(), vec![]),
                    ScSpecUdtUnionCaseV0::TupleV0(c) => (c.name.to_string(), c.type_.to_vec()),
                };
                let first = Some(ScVal::Symbol(name.as_str().try_into().ok()?));
                list(std::iter::once(first).chain(types.iter().map(sub)).collect())
            }
            ScSpecEntry::UdtEnumV0(x) if x.name == u.name => Some(ScVal::U32(x.cases.first()?.value)),
            _ => None,
        })?,
        _ => return None,
    })
}

/// Whether the new code stopped asking for a signature that the old code asked for.
pub fn opened(old: &BTreeSet<String>, new: &BTreeSet<String>) -> bool {
    new.len() < old.len() && new.is_subset(old)
}

/// How many extra entries this check may read from the network.
const READS: usize = if cfg!(target_family = "wasm") { 25 } else { 400 };

pub struct Checked {
    /// Functions where the old code asked for a signature and both versions could be compared.
    pub functions: BTreeSet<String>,
    pub opened: Vec<Finding>,
}

/// Tries the functions that take arguments, except the ones in `skip`. Only a lost signature becomes a finding:
/// made-up arguments say nothing about whether a call should work.
pub fn check(fork: &Rc<Fork>, id: &ScAddress, old: &[u8], code: &[u8; 32], skip: &BTreeSet<String>, [before, after]: [&Rc<Overrides>; 2], setup: &[Call]) -> Checked {
    let spec = soroban_spec::read::from_wasm(old).unwrap_or_default();
    let mut out = Checked { functions: BTreeSet::new(), opened: vec![] };
    let people = stored_addresses(fork, id);
    let nobody = ScAddress::Account(AccountId(PublicKey::PublicKeyTypeEd25519(Uint256([1; 32]))));
    let start = fork.loaded();
    for f in calls::functions(old) {
        // Made-up arguments read entries nobody asked for before, and each one is a request.
        if fork.loaded() - start > READS {
            break;
        }
        let function = f.name.to_string();
        if f.inputs.is_empty() || function.starts_with("__") || skip.contains(&function) {
            continue;
        }
        let takes_address = f.inputs.iter().any(|i| matches!(i.type_, ScSpecTypeDef::Address | ScSpecTypeDef::MuxedAddress | ScSpecTypeDef::Udt(_)));
        let who: Vec<_> = people.iter().chain([&nobody]).take(if takes_address { 5 } else { 1 }).collect();
        for w in who {
            let Some(args) = f.inputs.iter().map(|i| value(&i.type_, &spec, w, code, 0)).collect::<Option<Vec<_>>>() else { break };
            let call = Call { contract: id.clone(), function: function.clone(), args };
            // An entry that cannot be read ends this probe, not the rehearsal.
            let Ok(a) = fork.run(before, std::slice::from_ref(&call)) else { continue };
            if a.result.is_err() || a.signers.is_empty() {
                continue;
            }
            let steps: Vec<_> = setup.iter().chain([&call]).cloned().collect();
            let Ok(b) = fork.run(after, &steps) else { continue };
            if b.result.is_err() {
                continue;
            }
            out.functions.insert(function.clone());
            if opened(&a.signers, &b.signers) {
                out.opened.push(finding(&call, "made-up arguments".into(), &a.signers, &b.signers));
            }
            break;
        }
    }
    out
}

pub fn finding(call: &Call, source: String, old: &BTreeSet<String>, new: &BTreeSet<String>) -> Finding {
    let list =
        |s: &BTreeSet<String>| if s.is_empty() { "asks nobody to sign".to_string() } else { format!("asks {} to sign", s.iter().cloned().collect::<Vec<_>>().join(" and ")) };
    Finding {
        contract: call.contract.to_string(),
        function: call.function.clone(),
        args: call.args.iter().map(explain::show).collect(),
        source,
        status: Status::Opened,
        before: list(old),
        after: list(new),
        cause: Some(Cause::Unguarded { was: old.difference(new).cloned().collect(), anyone: new.is_empty() }),
        cost: None,
    }
}
