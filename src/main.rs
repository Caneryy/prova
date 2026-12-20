use clap::{Args, Parser, Subcommand};
use prova::{calls, fork::Fork, rehearse::*};
use std::{fs, path::PathBuf, process::exit, rc::Rc};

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
    /// Find the last upgrade of a contract and rehearse it again: the code before it against the code after it.
    Last(Last),
}

#[derive(Args)]
struct Last {
    /// Contract that was upgraded in the last 7 days or so (C...).
    id: String,
    #[arg(long, default_value = "mainnet")]
    network: String,
    #[arg(long)]
    rpc_url: Option<String>,
    #[arg(long)]
    html: Option<PathBuf>,
    #[arg(long)]
    json: Option<PathBuf>,
}

#[derive(Args, Default)]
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
    /// Also fail when a call works but answers differently.
    #[arg(long)]
    strict: bool,
    /// Save everything read from the network to this file.
    #[arg(long, conflicts_with = "state")]
    save_state: Option<PathBuf>,
    /// Rehearse offline on a file made with --save-state.
    #[arg(long)]
    state: Option<PathBuf>,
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
    let done = match Cli::parse().command {
        Command::Check(c) => check(c),
        Command::Last(l) => last(l),
    };
    match done {
        Ok(code) => exit(code),
        Err(e) => {
            eprintln!("prova could not finish: {e}");
            exit(2)
        }
    }
}

fn code(fork: &Fork, s: &str) -> Result<Vec<u8>, String> {
    let bytes = if is_hash(s) { uploaded(fork, s)? } else { fs::read(s).map_err(|e| format!("{s}: {e}"))? };
    if !bytes.starts_with(b"\0asm") {
        return Err(format!("{s} is not a WASM file"));
    }
    Ok(bytes)
}

fn connect(network: &str, custom: &Option<String>) -> Result<Rc<Fork>, String> {
    let url = match custom {
        Some(u) => u.clone(),
        None => default_rpc(network)?.into(),
    };
    Fork::new(&url)
}

fn last(l: Last) -> Result<i32, String> {
    let fork = connect(&l.network, &l.rpc_url)?;
    let (old, new, at) = calls::last_upgrade(&fork, &address(&l.id)?)?;
    println!("Upgraded at {at}\n  from {old}\n  to   {new}\n");
    check(Check {
        id: l.id,
        wasm: new,
        baseline: Some(old),
        network: l.network,
        rpc_url: l.rpc_url,
        replay: 25,
        ledgers: 17280,
        title: Some(format!("The upgrade of {at}")),
        html: l.html,
        json: l.json,
        ..Default::default()
    })
}

/// Exit code: 0 no break found, 1 something breaks, 2 nothing could be concluded.
fn check(c: Check) -> Result<i32, String> {
    let fork = match &c.state {
        Some(p) => Fork::load(&fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?)?,
        None => connect(&c.network, &c.rpc_url)?,
    };
    let mut assume = vec![];
    for a in &c.assume {
        let (i, w) = a.split_once('=').ok_or("--assume needs ID=CODE")?;
        assume.push((i.to_string(), code(&fork, w)?));
    }
    let options = Options {
        new: code(&fork, &c.wasm)?,
        baseline: c.baseline.as_ref().map(|b| code(&fork, b)).transpose()?,
        network: fork.saved.as_ref().map(|s| s.network.clone()).unwrap_or_else(|| c.rpc_url.clone().unwrap_or(c.network)),
        title: c.title.unwrap_or_else(|| "Upgrade rehearsal".into()),
        id: c.id,
        dependent: c.dependent,
        assume,
        call: c.call,
        after_upgrade: c.after_upgrade,
        replay: c.replay,
        ledgers: c.ledgers,
        strict: c.strict,
    };
    let (report, found) = rehearse(&fork, &options, &|_| {}, &|_, _, _| {})?;
    let write = |p: &Option<PathBuf>, s: &dyn Fn() -> String| p.as_ref().map_or(Ok(()), |p| fs::write(p, s()).map_err(|e| format!("{}: {e}", p.display())));
    write(&c.save_state, &|| fork.save(&options.network, &found))?;
    report.print();
    write(&c.json, &|| serde_json::to_string_pretty(&report.json()).unwrap())?;
    write(&c.html, &|| report.html())?;
    write(&c.markdown, &|| report.markdown())?;
    Ok(report.exit_code())
}
