//! A read-only fork of a live network. Entries load on first use; contract code can be swapped.
use crate::rpc::{Entry, Rpc};
use sha2::{Digest, Sha256};
use soroban_sdk::{
    testutils::{HostError, LedgerInfo, SnapshotSource, SnapshotSourceInput},
    xdr::*,
    Address, Env, IntoVal, String as SString, Symbol, TryFromVal, Val, Vec as SVec,
};
use std::{cell::RefCell, collections::HashMap, panic, rc::Rc};

pub struct Fork {
    pub rpc: Rpc,
    pub ledger: LedgerInfo,
    cache: RefCell<HashMap<LedgerKey, Option<Entry>>>,
    failure: RefCell<Option<String>>,
}

/// Contract code to use instead of what the network runs, by contract.
pub type Overrides = HashMap<ScAddress, Vec<u8>>;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Call {
    pub contract: ScAddress,
    pub function: String,
    pub args: Vec<ScVal>,
}

pub struct Outcome {
    pub result: Result<ScVal, String>,
    pub events: Vec<ContractEvent>,
    /// Every ledger key the call loaded from the fork.
    pub reads: Vec<LedgerKey>,
}

pub fn instance_key(id: &ScAddress) -> LedgerKey {
    LedgerKey::ContractData(LedgerKeyContractData {
        contract: id.clone(),
        key: ScVal::LedgerKeyContractInstance,
        durability: ContractDataDurability::Persistent,
    })
}

impl Fork {
    pub fn new(url: &str) -> Result<Rc<Self>, String> {
        let rpc = Rpc { url: url.into() };
        let net = rpc.call("getNetwork", serde_json::json!({}))?;
        let latest = rpc.call("getLatestLedger", serde_json::json!({}))?;
        let pass = net["passphrase"].as_str().ok_or("RPC did not return a network passphrase")?;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        let ledger = LedgerInfo {
            protocol_version: net["protocolVersion"].as_u64().unwrap_or(30) as u32,
            sequence_number: latest["sequence"].as_u64().ok_or("RPC did not return a ledger")? as u32,
            timestamp: now,
            network_id: Sha256::digest(pass.as_bytes()).into(),
            base_reserve: 5_000_000,
            min_persistent_entry_ttl: 4096,
            min_temp_entry_ttl: 16,
            max_entry_ttl: 6_312_000,
        };
        Ok(Rc::new(Fork { rpc, ledger, cache: Default::default(), failure: Default::default() }))
    }

    pub fn get(&self, key: &LedgerKey) -> Result<Option<Entry>, String> {
        if let Some(v) = self.cache.borrow().get(key) {
            return Ok(v.clone());
        }
        let v = self.rpc.entries(std::slice::from_ref(key))?.remove(0).1;
        self.cache.borrow_mut().insert(key.clone(), v.clone());
        Ok(v)
    }

    pub fn prefetch(&self, keys: &[LedgerKey]) -> Result<(), String> {
        let missing: Vec<_> = keys.iter().filter(|k| !self.cache.borrow().contains_key(*k)).cloned().collect();
        for (k, v) in self.rpc.entries(&missing)? {
            self.cache.borrow_mut().insert(k, v);
        }
        Ok(())
    }

    /// WASM the network runs for this contract now. `None` for built-in asset contracts.
    pub fn live_wasm(&self, id: &ScAddress) -> Result<Option<Vec<u8>>, String> {
        let (entry, _) = self.get(&instance_key(id))?.ok_or(format!("contract {id} not found on this network"))?;
        let LedgerEntryData::ContractData(ContractDataEntry { val: ScVal::ContractInstance(i), .. }) = entry.data else {
            return Err(format!("{id} has no contract instance"));
        };
        match i.executable {
            ContractExecutable::Wasm(h) => self.wasm_by_hash(h).map(Some),
            ContractExecutable::StellarAsset => Ok(None),
            ContractExecutable::ExternalRef(r) => {
                let key = LedgerKey::ContractData(LedgerKeyContractData {
                    contract: r.executable_owner,
                    key: ScVal::ExecutableTag(r.tag),
                    durability: ContractDataDurability::Persistent,
                });
                match self.get(&key)? {
                    Some((LedgerEntry { data: LedgerEntryData::ContractData(ContractDataEntry { val: ScVal::Bytes(b), .. }), .. }, _)) => {
                        let h: [u8; 32] = b.as_slice().try_into().map_err(|_| "bad code reference")?;
                        self.wasm_by_hash(Hash(h)).map(Some)
                    }
                    _ => Err(format!("{id} points to code that does not exist")),
                }
            }
        }
    }

    pub fn wasm_by_hash(&self, hash: Hash) -> Result<Vec<u8>, String> {
        match self.get(&LedgerKey::ContractCode(LedgerKeyContractCode { hash: hash.clone() }))? {
            Some((LedgerEntry { data: LedgerEntryData::ContractCode(c), .. }, _)) => Ok(c.code.to_vec()),
            _ => Err(format!("no contract code with hash {hash}")),
        }
    }

    /// Runs calls in order inside one throwaway environment and returns the last outcome.
    /// An earlier call that fails ends the run.
    pub fn run(self: &Rc<Self>, over: &Rc<Overrides>, calls: &[Call]) -> Result<Outcome, String> {
        let reads = Rc::new(RefCell::new(vec![]));
        let source = Source { fork: self.clone(), over: over.clone(), reads: reads.clone() };
        let ledger = self.ledger.clone();
        let mut events = vec![];
        let mut last = Err("nothing to run".to_string());
        let ran = panic::catch_unwind(panic::AssertUnwindSafe(|| {
            let mut env = Env::from_ledger_snapshot(SnapshotSourceInput {
                source: Rc::new(source),
                ledger_info: Some(ledger),
                snapshot: None,
            });
            env.set_config(soroban_sdk::testutils::EnvTestConfig { capture_snapshot_at_drop: false, ..Default::default() });
            env.mock_all_auths_allowing_non_root_auth();
            for c in calls {
                env.cost_estimate().budget().reset_default();
                let id = Address::from_string(&SString::from_str(&env, &c.contract.to_string()));
                let mut args: SVec<Val> = SVec::new(&env);
                for a in &c.args {
                    args.push_back(Val::try_from_val(&env, a).expect("argument does not convert"));
                }
                let f: Symbol = Symbol::new(&env, &c.function);
                let r = env.try_invoke_contract::<Val, soroban_sdk::Error>(&id, &f, args.into_val(&env));
                last = match r {
                    Ok(Ok(v)) => ScVal::try_from_val(&env, &v).map_err(|_| "result does not convert".into()),
                    Ok(Err(e)) => Err(format!("{e:?}")),
                    Err(Ok(e)) => Err(format!("{e:?}")),
                    Err(Err(e)) => Err(format!("{e:?}")),
                };
                if last.is_err() {
                    break;
                }
            }
            events = env.host().get_diagnostic_events().map(|e| e.0.into_iter().map(|e| e.event).collect()).unwrap_or_default();
        }));
        if let Some(f) = self.failure.borrow_mut().take() {
            return Err(f); // network trouble must never look like a broken contract
        }
        if ran.is_err() {
            last = Err("host panicked".into());
        }
        let reads = reads.borrow().clone();
        Ok(Outcome { result: last, events, reads })
    }
}

struct Source {
    fork: Rc<Fork>,
    over: Rc<Overrides>,
    reads: Rc<RefCell<Vec<LedgerKey>>>,
}

impl SnapshotSource for Source {
    fn get(&self, key: &Rc<LedgerKey>) -> Result<Option<(Rc<LedgerEntry>, Option<u32>)>, HostError> {
        self.reads.borrow_mut().push((**key).clone());
        if let LedgerKey::ContractCode(c) = &**key {
            for w in self.over.values() {
                let h: [u8; 32] = Sha256::digest(w).into();
                if c.hash.0 == h {
                    let data = LedgerEntryData::ContractCode(ContractCodeEntry {
                        ext: ContractCodeEntryExt::V0,
                        hash: Hash(h),
                        code: w.clone().try_into().unwrap(),
                    });
                    let e = LedgerEntry { last_modified_ledger_seq: 0, data, ext: LedgerEntryExt::V0 };
                    return Ok(Some((Rc::new(e), Some(self.fork.ledger.sequence_number + 100_000))));
                }
            }
        }
        let got = self.fork.get(key).map_err(|e| {
            self.fork.failure.borrow_mut().get_or_insert(e);
            HostError::from((ScErrorType::Storage, ScErrorCode::InternalError))
        })?;
        Ok(got.map(|(mut e, live)| {
            if let LedgerEntryData::ContractData(d) = &mut e.data {
                if let (ScVal::ContractInstance(i), Some(w)) = (&mut d.val, self.over.get(&d.contract)) {
                    i.executable = ContractExecutable::Wasm(Hash(Sha256::digest(w).into()));
                }
            }
            (Rc::new(e), live)
        }))
    }
}
