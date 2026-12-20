use clap::{Args, Parser, Subcommand};
use prova::{calls, fork::Fork, gate, plan::*, rehearse::*, watch::WatchOptions};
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
    /// Rehearse several upgrades that belong together, and every state on the way.
    Plan(Plan),
    /// Find the contracts yours depends on, and test their recent and waiting upgrades against yours.
    Watch(Watch),
    /// Rehearse a proposal waiting in a Prova Gate.
    Proposal(ProposalArgs),
}

#[derive(Args)]
struct Plan {
    /// One upgrade as ID=NEW or ID=OLD..NEW, in the order you want to do them. CODE is a file or a hash. Repeatable.
    #[arg(long, required = true)]
    step: Vec<String>,
    /// Another contract to keep working. Repeatable.
    #[arg(long)]
    dependent: Vec<String>,
    /// All steps run in one transaction, so states on the way do not count as a failure.
    #[arg(long)]
    atomic: bool,
    /// Recent transactions to replay for each contract.
    #[arg(long, default_value_t = 0)]
    replay: usize,
    #[arg(long)]
    title: Option<String>,
    #[command(flatten)]
    net: Net,
}

#[derive(Args)]
struct ProposalArgs {
    /// Address of the Gate.
    gate: String,
    /// Number of the proposal.
    number: u32,
    #[command(flatten)]
    net: Net,
}

#[derive(Args)]
struct Net {
    #[arg(long, default_value = "mainnet")]
    network: String,
    #[arg(long)]
    rpc_url: Option<String>,
    #[arg(long, conflicts_with = "state")]
    save_state: Option<PathBuf>,
    #[arg(long)]
    state: Option<PathBuf>,
    #[arg(long)]
    json: Option<PathBuf>,
}

impl Net {
    fn fork(&self) -> Result<Rc<Fork>, String> {
        match &self.state {
            Some(p) => Fork::load(&fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?),
            None => connect(&self.network, &self.rpc_url),
        }
    }

    fn finish(&self, fork: &Fork, r: &PlanReport) -> Result<i32, String> {
        let write = |p: &Option<PathBuf>, s: String| p.as_ref().map_or(Ok(()), |p| fs::write(p, s).map_err(|e| format!("{}: {e}", p.display())));
        if self.save_state.is_some() {
            write(&self.save_state, fork.save(&self.network, &Default::default()))?;
        }
        println!("{}", r.text());
        write(&self.json, serde_json::to_string_pretty(&r.json()).unwrap())?;
        Ok(r.exit_code())
    }
}

fn plan(p: Plan) -> Result<i32, String> {
    let fork = p.net.fork()?;
    let mut o = PlanOptions { dependent: p.dependent, atomic: p.atomic, replay: p.replay, ledgers: 17280, title: p.title.unwrap_or_default(), ..Default::default() };
    o.network = fork.saved.as_ref().map(|s| s.network.clone()).unwrap_or(p.net.network.clone());
    for s in &p.step {
        let (id, c) = s.split_once('=').ok_or("--step needs ID=NEW or ID=OLD..NEW")?;
        // A path may contain "..", so only split when the left side is a code hash.
        let (old, new) = match c.split_once("..") {
            Some((a, b)) if is_hash(a) => (Some(code(&fork, a)?), b),
            _ => (None, c),
        };
        o.upgrades.push(Upgrade { id: id.into(), old, new: code(&fork, new)? });
    }
    let r = rehearse_plan(&fork, &o, &|_| {}, &|_, _, _| {})?;
    p.net.finish(&fork, &r)
}

fn proposal(a: ProposalArgs) -> Result<i32, String> {
    let fork = a.net.fork()?;
    let p = gate::proposal(&fork, &a.gate, a.number)?;
    let g = gate::gate(&fork, &a.gate)?;
    println!("Proposal {} is {}, with {} of {} approvals.", p.id, p.state, p.approvals.len(), g.approvals);
    for s in &p.steps {
        println!("  {}.{}({})", s.contract, s.function, s.args.join(", "));
    }
    let (mut o, dry) = gate::plan(&fork, &p)?;
    o.network = a.net.network.clone();
    match &dry {
        Ok(()) => println!("The steps themselves run.\n"),
        Err(e) => println!("The steps do not run today: {e}\n"),
    }
    if o.upgrades.is_empty() {
        return Err("this proposal upgrades nothing".into());
    }
    let r = rehearse_plan(&fork, &o, &|_| {}, &|_, _, _| {})?;
    let exit = a.net.finish(&fork, &r)?;
    Ok(if dry.is_err() && p.state == "open" { 1 } else { exit })
}

#[derive(Args)]
struct Watch {
    /// Your contract (C...).
    id: String,
    /// Also test this call, as NAME or NAME:ARG,ARG. Repeatable.
    #[arg(long)]
    call: Vec<String>,
    /// Run a contract with other code, as ID=CODE, to look back at a past moment. Repeatable.
    #[arg(long)]
    assume: Vec<String>,
    /// Test this upgrade instead of looking them up, as ID=OLDHASH..NEWHASH. Repeatable.
    #[arg(long)]
    changed: Vec<String>,
    /// Recent transactions to replay.
    #[arg(long, default_value_t = 15)]
    replay: usize,
    #[command(flatten)]
    net: Net,
}

fn watch(w: Watch) -> Result<i32, String> {
    let fork = w.net.fork()?;
    let mut o = WatchOptions { id: w.id, call: w.call, replay: w.replay, ..Default::default() };
    o.network = fork.saved.as_ref().map(|s| s.network.clone()).unwrap_or(w.net.network.clone());
    for a in &w.assume {
        let (i, c) = a.split_once('=').ok_or("--assume needs ID=CODE")?;
        o.assume.push((i.to_string(), code(&fork, c)?));
    }
    o.changes = w.changed.iter().map(|c| prova::watch::parse_change(c)).collect::<Result<_, _>>()?;
    let r = prova::watch::watch(&fork, &o, &|_| {})?;
    print!("{}", r.text());
    if let Some(p) = &w.net.json {
        fs::write(p, serde_json::to_string_pretty(&r.json()).unwrap()).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    Ok(r.exit_code())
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
    /// This answer must not change, or only a little: NAME or NAME=2%. Repeatable.
    #[arg(long, value_name = "NAME[=PERCENT]")]
    keep: Vec<String>,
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
        Command::Plan(p) => plan(p),
        Command::Proposal(p) => proposal(p),
        Command::Watch(w) => watch(w),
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
        keep: c.keep,
    };
    let (report, found) = rehearse(&fork, &options, &|_| {}, &|_, _, _| {})?;
    let write = |p: &Option<PathBuf>, s: &dyn Fn() -> String| p.as_ref().map_or(Ok(()), |p| fs::write(p, s()).map_err(|e| format!("{}: {e}", p.display())));
    write(&c.save_state, &|| fork.save(&options.network, &found))?;
    print!("{}", report.text());
    write(&c.json, &|| serde_json::to_string_pretty(&report.json()).unwrap())?;
    write(&c.html, &|| report.html())?;
    write(&c.markdown, &|| report.markdown())?;
    Ok(report.exit_code())
}
