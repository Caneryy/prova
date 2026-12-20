mod calls;
mod explain;
mod fork;
mod report;
mod rpc;

use clap::{Args, Parser, Subcommand};
use explain::Cause;
use fork::{Call, Fork, Overrides};
use report::{Finding, Report, Status};
use sha2::{Digest, Sha256};
use soroban_sdk::xdr::{Hash, LedgerKey, ScAddress, ScVal};
use std::{collections::BTreeSet, fs, path::PathBuf, process::exit, rc::Rc};

/// Rehearse a Soroban contract upgrade against real ledger state before you ship it.
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run real calls on the current code and on the new code, and compare.
    Check(Check),
}

#[derive(Args)]
struct Check {
    /// Contract you want to upgrade (C...).
    #[arg(long)]
    id: String,
    /// New code: a .wasm file, or the hash of code already uploaded to the network.
    #[arg(long)]
    wasm: String,
    /// mainnet or testnet.
    #[arg(long, default_value = "mainnet")]
    network: String,
    /// Your own RPC endpoint. Public ones are slow and rate limited.
    #[arg(long)]
    rpc_url: Option<String>,
    /// Compare with this code instead of what the network runs now.
    #[arg(long)]
    baseline: Option<String>,
    /// Another contract that calls yours. Its argument-free functions are rehearsed too. Repeatable.
    #[arg(long)]
    dependent: Vec<String>,
    /// Run another contract with different code on both sides, as ID=CODE. Repeatable.
    #[arg(long)]
    assume: Vec<String>,
    /// Also rehearse this call, as NAME or NAME:ARG,ARG. An argument is an address or a base64 XDR value. Repeatable.
    #[arg(long)]
    call: Vec<String>,
    /// Your migration step. Runs on the new code before every call. Same format as --call. Repeatable.
    #[arg(long)]
    after_upgrade: Vec<String>,
    /// How many recent transactions to replay. 0 turns replay off.
    #[arg(long, default_value_t = 25)]
    replay: usize,
    /// How far back to look for transactions, in ledgers (17280 is about a day).
    #[arg(long, default_value_t = 17280)]
    ledgers: u32,
    /// Title shown in the report.
    #[arg(long)]
    title: Option<String>,
    #[arg(long)]
    json: Option<PathBuf>,
    #[arg(long)]
    html: Option<PathBuf>,
    /// Markdown summary, for example for a GitHub job summary.
    #[arg(long)]
    markdown: Option<PathBuf>,
}

fn main() {
    std::panic::set_hook(Box::new(|_| {})); // the host panics on traps we already report
    let Command::Check(c) = Cli::parse().command;
    match check(c) {
        Ok(code) => exit(code),
        Err(e) => {
            eprintln!("prova could not finish: {e}");
            exit(2)
        }
    }
}

fn address(s: &str) -> Result<ScAddress, String> {
    match s.parse() {
        Ok(a @ ScAddress::Contract(_)) => Ok(a),
        _ => Err(format!("{s} is not a contract address")),
    }
}

fn code(fork: &Fork, s: &str) -> Result<Vec<u8>, String> {
    let is_hash = s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit());
    let bytes = if is_hash {
        let h: [u8; 32] = hex::decode(s).unwrap().try_into().unwrap();
        fork.wasm_by_hash(Hash(h))?
    } else {
        fs::read(s).map_err(|e| format!("{s}: {e}"))?
    };
    if !bytes.starts_with(b"\0asm") {
        return Err(format!("{s} is not a WASM file"));
    }
    Ok(bytes)
}

/// Exit code: 0 no break found, 1 something breaks, 2 nothing could be concluded.
fn check(c: Check) -> Result<i32, String> {
    let url = c.rpc_url.clone().unwrap_or(match c.network.as_str() {
        "mainnet" => "https://mainnet.sorobanrpc.com".into(),
        "testnet" => "https://soroban-testnet.stellar.org".into(),
        n => return Err(format!("unknown network {n}, use mainnet or testnet, or pass --rpc-url")),
    });
    let fork = Fork::new(&url)?;
    let id = address(&c.id)?;
    let new = code(&fork, &c.wasm)?;
    let live = fork.live_wasm(&id)?.ok_or("this is a built-in asset contract, it has no code to upgrade")?;
    let old = match &c.baseline {
        Some(b) => code(&fork, b)?,
        None => live,
    };

    let mut before = Overrides::new();
    for a in &c.assume {
        let (i, w) = a.split_once('=').ok_or("--assume needs ID=CODE")?;
        before.insert(address(i)?, code(&fork, w)?);
    }
    let mut after = before.clone();
    before.insert(id.clone(), old.clone());
    after.insert(id.clone(), new.clone());
    let (before, after) = (Rc::new(before), Rc::new(after));

    let setup = c.after_upgrade.iter().map(|s| calls::parse(&id, s)).collect::<Result<Vec<_>, _>>()?;

    let mut plan: Vec<(Call, String)> = calls::argument_free(&id, &old).into_iter().map(|c| (c, "argument-free function".into())).collect();
    for t in &c.call {
        plan.push((calls::parse(&id, t)?, "given with --call".into()));
    }
    let mut dependents = BTreeSet::new();
    for d in &c.dependent {
        let d = address(d)?;
        let w = match before.get(&d) {
            Some(w) => w.clone(),
            None => fork.live_wasm(&d)?.ok_or("a dependent cannot be a built-in asset contract")?,
        };
        plan.extend(calls::argument_free(&d, &w).into_iter().map(|c| (c, "dependent contract".into())));
        dependents.insert(d.to_string());
    }
    let found = calls::recent(&fork, &id, c.ledgers, c.replay)?;
    for r in &found.replays {
        if r.call.contract != id {
            dependents.insert(r.call.contract.to_string());
        }
        plan.push((r.call.clone(), format!("transaction {}", r.tx)));
    }

    plan.extend(calls::by_address(&id, &old, &found.replays).into_iter().map(|c| (c, "address from recent traffic".into())));

    // Dropping a function on purpose is listed in the report. It is a break only if someone really calls it.
    let kept: BTreeSet<String> = calls::functions(&new).iter().map(|f| f.name.to_string()).collect();
    plan.retain(|(c, source)| {
        let probe = source == "argument-free function" || source == "address from recent traffic";
        c.contract != id || !probe || kept.contains(&c.function)
    });
    let mut once = std::collections::HashSet::new();
    plan.retain(|(c, _)| once.insert(c.clone()));

    let (so, sn) = (explain::structs(&old), explain::structs(&new));
    let mut reads: BTreeSet<LedgerKey> = BTreeSet::new();
    let mut findings = vec![];
    let mut setup_error = None;
    if !setup.is_empty() {
        let o = fork.run(&after, &setup)?;
        if let Err(e) = &o.result {
            setup_error = Some(format!("{e}: {:?}", explain::from_events(&o.events, e)));
        }
    }
    for (call, source) in plan {
        let a = fork.run(&before, std::slice::from_ref(&call))?;
        let mut steps = setup.clone();
        steps.push(call.clone());
        let b = fork.run(&after, &steps)?;
        reads.extend(a.reads.iter().chain(&b.reads).cloned());
        let (status, cause) = match (&a.result, &b.result) {
            (Ok(x), Ok(y)) if x == y => (Status::Same, None),
            (Ok(_), Ok(_)) => (Status::Changed, None),
            (Err(_), Err(_)) => (Status::Inconclusive, None),
            (Err(_), Ok(_)) => (Status::Fixed, None),
            (Ok(_), Err(e)) => {
                let event = explain::from_events(&b.events, e);
                let stale = explain::stale_entries(&fork, &id, &b.reads, &so, &sn);
                let cause = match event {
                    Cause::Other { .. } => stale.into_iter().next().unwrap_or(event),
                    c => c,
                };
                (Status::Broken, Some(cause))
            }
        };
        let text = |r: &Result<ScVal, String>| match r {
            Ok(v) => explain::show(v),
            Err(e) => e.clone(),
        };
        findings.push(Finding {
            contract: call.contract.to_string(),
            function: call.function,
            args: call.args.iter().map(explain::show).collect(),
            source,
            status,
            before: text(&a.result),
            after: text(&b.result),
            cause,
        });
    }

    let all: Vec<LedgerKey> = reads.iter().cloned().collect();
    let stale_entries = explain::stale_entries(&fork, &id, &all, &so, &sn);
    let seq = fork.ledger.sequence_number;
    let mut archived = 0;
    let mut data_entries = 0;
    for k in &all {
        if let (LedgerKey::ContractData(_), Some((_, live))) = (k, fork.get(k)?) {
            data_entries += 1;
            archived += live.is_some_and(|l| l < seq) as usize;
        }
    }
    let tried: BTreeSet<_> = findings
        .iter()
        .filter(|f| f.contract == c.id && f.status != Status::Inconclusive)
        .map(|f| f.function.clone())
        .collect();
    let names: BTreeSet<String> = calls::functions(&old).iter().map(|f| f.name.to_string()).filter(|n| !n.starts_with("__")).collect();
    let sha = |w: &[u8]| hex::encode(Sha256::digest(w));
    let report = Report {
        title: c.title.unwrap_or_else(|| "Upgrade rehearsal".into()),
        contract: c.id.clone(),
        network: if c.rpc_url.is_some() { url } else { c.network },
        ledger: seq,
        rehearsed_at: fork.ledger.timestamp,
        old_hash: sha(&old),
        new_hash: sha(&new),
        assumed: c.assume,
        after_upgrade: c.after_upgrade,
        setup_error,
        type_changes: explain::type_changes(&so, &sn),
        removed_functions: names.difference(&kept).cloned().collect(),
        stale_entries,
        functions_total: names.len(),
        untested: names.difference(&tried).cloned().collect(),
        dependents: dependents.into_iter().collect(),
        data_entries,
        archived,
        transactions_seen: found.transactions_seen,
        replayed: found.replays.len(),
        replay_truncated: found.truncated,
        findings,
    };
    report.print();
    let write = |p: &Option<PathBuf>, s: String| p.as_ref().map_or(Ok(()), |p| fs::write(p, s).map_err(|e| format!("{}: {e}", p.display())));
    write(&c.json, serde_json::to_string_pretty(&report).unwrap())?;
    write(&c.html, report.html())?;
    write(&c.markdown, report.markdown())?;
    Ok(report.exit_code())
}
