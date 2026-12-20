# Options of `prova check`

| Option | Use |
|---|---|
| `--replay 50 --ledgers 60000` | Replay more transactions from further back |
| `--dependent C...` | Also rehearse a contract that calls yours |
| `--call balance:G...` | Add a call. Arguments are addresses or base64 XDR |
| `--after-upgrade migrate` | Run your migration on the new code first |
| `--baseline CODE`, `--assume C...=CODE` | Rehearse a past or planned combination of versions |
| `--keep NAME` | This answer must not change. `--keep price=2%` lets a number move by that much. A rule that no call tested ends with exit code 2, not with a pass |
| `--strict` | Also fail when a call works but answers differently |
| `--save-state FILE`, `--state FILE` | Save the data a rehearsal read, and repeat it offline |
| `--rpc-url URL` | Use your own RPC endpoint |

## Other commands

`prova last C...` finds a contract's most recent upgrade, within the week or so that RPC keeps, and rehearses it again.

`prova watch C...` finds the contracts this one depends on: those its calls reach and those whose address it stores. It tests their upgrades of the last week, and upgrades that wait in a Gate, against your contract. `--call` adds calls, `--assume` looks back with older code, and `--changed ID=OLDHASH..NEWHASH` names an upgrade instead of looking for one.

`prova plan --step ID=NEW --step ID=NEW` rehearses upgrades that belong together. Add `--atomic` when they go into one transaction.

`prova proposal GATE NUMBER` rehearses a proposal that waits in a Gate, with its exact calls.

The Node command in [INTEGRATE.md](INTEGRATE.md) takes the same options, except `--strict`, `--ledgers`, `--save-state`, `--title` and `--markdown`.
