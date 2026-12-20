//! A read-only fork of a live network. Entries load on first use; contract code can be swapped.
use crate::rpc::{Entry, Rpc};
use sha2::{Digest, Sha256};
use soroban_env_host::{
    budget::Budget,
    storage::{SnapshotSource, Storage},
    xdr::*,
    DiagnosticLevel, Host, HostError, InvocationResourceLimits, LedgerInfo,
};
use std::{
    cell::RefCell,
    collections::{BTreeSet, HashMap},
    panic,
    rc::Rc,
};

pub struct Fork {
    pub rpc: Rpc,
    /// Set when the state came from a file. Nothing is fetched then.
    pub saved: Option<Saved>,
    pub ledger: LedgerInfo,
    cache: RefCell<HashMap<LedgerKey, Option<Entry>>>,
    failure: RefCell<Option<String>>,
}

/// Contract code to use instead of what the network runs, by contract.
pub type Overrides = HashMap<ScAddress, Vec<u8>>;

/// Everything a rehearsal read from the network, so it can be repeated without it.
#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct Saved {
    pub network: String,
    pub protocol: u32,
    pub sequence: u32,
    pub timestamp: u64,
    pub network_id: String,
    /// Key, entry if it exists, and the ledger it lives until, all base64 XDR.
    pub entries: Vec<(String, Option<String>, Option<u32>)>,
    pub replays: Vec<SavedReplay>,
    pub transactions_seen: usize,
    pub truncated: bool,
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct SavedReplay {
    pub contract: String,
    pub function: String,
    pub args: Vec<String>,
    pub tx: String,
}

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
    /// Addresses that would have to sign for the last call.
    pub signers: BTreeSet<String>,
    /// Processor instructions the last call used.
    pub instructions: i64,
}

pub fn instance_key(id: &ScAddress) -> LedgerKey {
    LedgerKey::ContractData(LedgerKeyContractData { contract: id.clone(), key: ScVal::LedgerKeyContractInstance, durability: ContractDataDurability::Persistent })
}

impl Fork {
    pub fn new(url: &str) -> Result<Rc<Self>, String> {
        let rpc = Rpc { url: url.into() };
        let net = rpc.call("getNetwork", serde_json::json!({}))?;
        let latest = rpc.call("getLatestLedger", serde_json::json!({}))?;
        let pass = net["passphrase"].as_str().ok_or("RPC did not return a network passphrase")?;
        let now = latest["closeTime"].as_str().and_then(|t| t.parse().ok()).ok_or("RPC did not return the ledger time")?;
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
        Ok(Rc::new(Fork { rpc, saved: None, ledger, cache: Default::default(), failure: Default::default() }))
    }

    pub fn load(text: &str) -> Result<Rc<Self>, String> {
        let bad = |e: String| format!("this is not a saved state: {e}");
        let mut saved: Saved = serde_json::from_str(text).map_err(|e| bad(e.to_string()))?;
        let mut cache = HashMap::new();
        for (k, e, live) in saved.entries.drain(..) {
            let key = LedgerKey::from_xdr_base64(&k, Limits::none()).map_err(|e| bad(e.to_string()))?;
            let entry = match e {
                Some(e) => Some((LedgerEntry::from_xdr_base64(&e, Limits::none()).map_err(|e| bad(e.to_string()))?, live)),
                None => None,
            };
            cache.insert(key, entry);
        }
        let id: [u8; 32] = hex::decode(&saved.network_id).ok().and_then(|v| v.try_into().ok()).ok_or(bad("bad network id".into()))?;
        let ledger = LedgerInfo {
            protocol_version: saved.protocol,
            sequence_number: saved.sequence,
            timestamp: saved.timestamp,
            network_id: id,
            base_reserve: 5_000_000,
            min_persistent_entry_ttl: 4096,
            min_temp_entry_ttl: 16,
            max_entry_ttl: 6_312_000,
        };
        Ok(Rc::new(Fork { rpc: Rpc::new(""), saved: Some(saved), ledger, cache: RefCell::new(cache), failure: Default::default() }))
    }

    pub fn save(&self, network: &str, found: &crate::calls::Found) -> String {
        let b64 = |v: &ScVal| v.to_xdr_base64(Limits::none()).unwrap();
        let mut entries: Vec<_> = self
            .cache
            .borrow()
            .iter()
            .map(|(k, e)| (k.to_xdr_base64(Limits::none()).unwrap(), e.as_ref().map(|e| e.0.to_xdr_base64(Limits::none()).unwrap()), e.as_ref().and_then(|e| e.1)))
            .collect();
        entries.sort();
        let replay = |r: &crate::calls::Replay| SavedReplay {
            contract: r.call.contract.to_string(),
            function: r.call.function.clone(),
            args: r.call.args.iter().map(b64).collect(),
            tx: r.tx.clone(),
        };
        serde_json::to_string(&Saved {
            network: network.into(),
            protocol: self.ledger.protocol_version,
            sequence: self.ledger.sequence_number,
            timestamp: self.ledger.timestamp,
            network_id: hex::encode(self.ledger.network_id),
            entries,
            replays: found.replays.iter().map(replay).collect(),
            transactions_seen: found.transactions_seen,
            truncated: found.truncated,
        })
        .unwrap()
    }

    pub fn get(&self, key: &LedgerKey) -> Result<Option<Entry>, String> {
        if let Some(v) = self.cache.borrow().get(key) {
            return Ok(v.clone());
        }
        if self.saved.is_some() {
            return Err("the saved state lacks an entry this code reads. Run again without --state".into());
        }
        let v = self.rpc.entries(std::slice::from_ref(key))?.remove(0).1;
        self.cache.borrow_mut().insert(key.clone(), v.clone());
        Ok(v)
    }

    /// How many entries were loaded so far.
    pub fn loaded(&self) -> usize {
        self.cache.borrow().len()
    }

    pub fn keys(&self) -> Vec<LedgerKey> {
        self.cache.borrow().keys().cloned().collect()
    }

    pub fn prefetch(&self, keys: &[LedgerKey]) -> Result<(), String> {
        let missing: Vec<_> = keys.iter().filter(|k| !self.cache.borrow().contains_key(*k)).cloned().collect();
        for (k, v) in self.rpc.entries(&missing)? {
            self.cache.borrow_mut().insert(k, v);
        }
        Ok(())
    }

    /// Loads the instances and the code of these contracts in two requests.
    pub fn prefetch_code(&self, ids: &[ScAddress]) -> Result<(), String> {
        if self.saved.is_some() {
            return Ok(());
        }
        self.prefetch(&ids.iter().map(instance_key).collect::<Vec<_>>())?;
        let mut codes = vec![];
        for id in ids {
            if let Some((LedgerEntry { data: LedgerEntryData::ContractData(ContractDataEntry { val: ScVal::ContractInstance(i), .. }), .. }, _)) = self.get(&instance_key(id))? {
                if let ContractExecutable::Wasm(hash) = i.executable {
                    codes.push(LedgerKey::ContractCode(LedgerKeyContractCode { hash }));
                }
            }
        }
        codes.sort();
        codes.dedup();
        self.prefetch(&codes)
    }

    /// Hash of the code this contract runs, if it is plain WASM.
    pub fn live_hash(&self, id: &ScAddress) -> Result<Option<String>, String> {
        Ok(self.live_wasm(id)?.map(|w| hex::encode(Sha256::digest(w))))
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
        self.run_without(over, calls, vec![])
    }

    /// Like `run`, as if the `hidden` entries had never been stored.
    pub fn run_without(self: &Rc<Self>, over: &Rc<Overrides>, calls: &[Call], hidden: Vec<LedgerKey>) -> Result<Outcome, String> {
        let reads = Rc::new(RefCell::new(vec![]));
        let source = Source { fork: self.clone(), over: over.clone(), hidden, reads: reads.clone() };
        let ledger = self.ledger.clone();
        let mut events = vec![];
        let mut last = Err("nothing to run".to_string());
        let (mut signers, mut instructions) = (BTreeSet::new(), 0);
        let ran = panic::catch_unwind(panic::AssertUnwindSafe(|| {
            let budget = Budget::default();
            let host = Host::with_storage_and_budget(Storage::with_recording_footprint(Rc::new(source)), budget.clone());
            let ready = (|| {
                host.set_source_account(AccountId(PublicKey::PublicKeyTypeEd25519(Uint256([0; 32]))))?;
                host.set_diagnostic_level(DiagnosticLevel::Debug)?;
                host.set_base_prng_seed([0; 32])?;
                host.enable_invocation_metering();
                host.set_invocation_resource_limits(Some(mainnet_limits()))?;
                host.set_ledger_info(ledger)?;
                host.switch_to_recording_auth(false)
            })();
            if let Err(e) = ready {
                last = Err(format!("the host did not start: {:?}", e.error));
                return;
            }
            for c in calls {
                let _ = budget.reset_default();
                let f = HostFunction::InvokeContract(InvokeContractArgs {
                    contract_address: c.contract.clone(),
                    function_name: c.function.as_str().try_into().unwrap_or_default(),
                    args: c.args.clone().try_into().unwrap_or_default(),
                });
                last = host.invoke_function(f).map_err(|e| format!("{:?}", e.error));
                if last.is_err() {
                    break;
                }
            }
            if last.is_ok() {
                signers = host.get_recorded_auth_payloads().unwrap_or_default().into_iter().filter_map(|p| p.address).map(|a| a.to_string()).collect();
            }
            instructions = host.get_last_invocation_resources().map_or(0, |r| r.instructions);
            events = host.get_diagnostic_events().map(|e| e.0.into_iter().map(|e| e.event).collect()).unwrap_or_default();
        }));
        if let Some(f) = self.failure.borrow_mut().take() {
            return Err(f); // network trouble must never look like a broken contract
        }
        if ran.is_err() {
            last = Err("host panicked".into());
        }
        let reads = reads.borrow().clone();
        Ok(Outcome { result: last, events, reads, signers, instructions })
    }
}

struct Source {
    fork: Rc<Fork>,
    over: Rc<Overrides>,
    hidden: Vec<LedgerKey>,
    reads: Rc<RefCell<Vec<LedgerKey>>>,
}

impl SnapshotSource for Source {
    fn get(&self, key: &Rc<LedgerKey>) -> Result<Option<(Rc<LedgerEntry>, Option<u32>)>, HostError> {
        self.reads.borrow_mut().push((**key).clone());
        if self.hidden.contains(key) {
            return Ok(None);
        }
        if let LedgerKey::ContractCode(c) = &**key {
            for w in self.over.values() {
                let h: [u8; 32] = Sha256::digest(w).into();
                if c.hash.0 == h {
                    let data = LedgerEntryData::ContractCode(ContractCodeEntry { ext: ContractCodeEntryExt::V0, hash: Hash(h), code: w.clone().try_into().unwrap() });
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

/// Mainnet's limits per transaction on 2026-07-10, as listed in soroban-sdk 30.1.
fn mainnet_limits() -> InvocationResourceLimits {
    InvocationResourceLimits {
        instructions: 400_000_000,
        mem_bytes: 41_943_040,
        disk_read_entries: 200,
        write_entries: 200,
        ledger_entries: 400,
        disk_read_bytes: 200_000,
        write_bytes: 132_096,
        contract_events_size_bytes: 16_384,
        max_contract_data_key_size_bytes: 250,
        max_contract_data_entry_size_bytes: 65_536,
        max_contract_code_entry_size_bytes: 131_072,
    }
}
