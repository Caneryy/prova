#!/usr/bin/env bash
# Removes one rule of the Gate at a time, in a copy, and checks that a test notices. Needs Rust and Python 3.
set -uo pipefail
cd "$(dirname "$0")"
copy=$(mktemp -d); trap 'rm -rf "$copy"' EXIT
mkdir "$copy/gate"; cp -R fixtures "$copy/"; cp -R gate/src gate/Cargo.toml gate/Cargo.lock "$copy/gate/"
[ -f rust-toolchain.toml ] && cp rust-toolchain.toml "$copy/"
export CARGO_TARGET_DIR="$PWD/gate/target/mutants"
missed=0
mutant() { # rule that is removed, text in lib.rs, its replacement
  cp gate/src/lib.rs "$copy/gate/src/lib.rs"
  python3 - "$copy/gate/src/lib.rs" "$2" "$3" <<'P' || { echo "??       $1: the text is not in lib.rs exactly once"; missed=1; return; }
import sys
p, old, new = sys.argv[1:]; s = open(p).read()
if s.count(old) != 1: sys.exit(1)
open(p, "w").write(s.replace(old, new))
P
  if ! (cd "$copy/gate" && cargo test --locked --no-run >"$copy/log" 2>&1); then echo "??       $1: does not compile"; tail -5 "$copy/log"; missed=1; return; fi
  if (cd "$copy/gate" && cargo test --locked >"$copy/log" 2>&1); then echo "MISSED   $1"; missed=1
  else echo "noticed  $1, by $(grep -cE '^test .* FAILED$' "$copy/log") tests"; fi
}
mutant "signatures of reviewers" "who.require_auth();" ""
mutant "only reviewers decide" "if rules.reviewers.contains(who)" "if true"
mutant "nobody approves twice" "if p.approvals.contains(&reviewer_)" "if false"
mutant "enough approvals" "if p.approvals.len() < Self::rules(env.clone()).approvals" "if false"
mutant "the waiting time" "if now < p.ready_at" "if false"
mutant "the first second" "if now < p.ready_at" "if now <= p.ready_at"
mutant "the end of the window" "if now > p.expires_at" "if false"
mutant "the last second" "if now > p.expires_at" "if now >= p.expires_at"
mutant "a closed proposal stays closed" "if p.state == State::Open" "if true"
mutant "closing before the steps run" "p.state = State::Applied;" ""
mutant "the code that was reviewed still runs" "if s.before.is_some() && code(&s.contract) != s.before" "if false"
mutant "each step brings the approved code" "if code(&s.contract) != s.after.or(was)" "if false"
mutant "old code is checked when proposing" "if code(&s.contract).as_ref() != Some(b)" "if false"
mutant "an upgrade names old and new code" "s.before.is_some() != s.after.is_some() ||" ""
mutant "the Gate never calls itself" "|| s.contract == env.current_contract_address()" ""
mutant "at least one approval" "rules.approvals == 0 ||" ""
mutant "no more approvals than reviewers" "rules.approvals > n ||" ""
mutant "no reviewer twice" "if rules.reviewers.first_index_of(&r) != Some(i as u32)" "if false"
[ $missed = 0 ] && echo "Every removed rule was noticed."
exit $missed
