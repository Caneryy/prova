// Everything that writes to the network. Loaded only when somebody connects a wallet.
import { Address, BASE_FEE, Contract, Keypair, Networks, Operation, TransactionBuilder, contract, nativeToScVal, rpc, scValToNative, xdr } from "@stellar/stellar-sdk";
import { getAddress, getNetworkDetails, isConnected, requestAccess, signTransaction } from "@stellar/freighter-api";

const server = new rpc.Server("https://soroban-testnet.stellar.org"), passphrase = Networks.TESTNET;
const bytes = hex => xdr.ScVal.scvBytes(Uint8Array.from(hex.match(/../g) ?? [], h => parseInt(h, 16)));
const sym = s => xdr.ScVal.scvSymbol(s), addr = a => Address.fromString(a).toScVal();
// Contract structs are maps with sorted keys.
const struct = o => xdr.ScVal.scvMap(Object.keys(o).sort().map(k => new xdr.ScMapEntry({ key: sym(k), val: o[k] })));

// A passkey wallet is a contract, so somebody else has to send its transactions and pay the fee.
// On testnet that is a throwaway account this browser makes for itself. It approves nothing.
let payer;
async function sponsor() {
  if (payer) return payer;
  const kept = localStorage.getItem("prova-fees"), key = kept ? Keypair.fromSecret(kept) : Keypair.random();
  try { await server.getAccount(key.publicKey()); }
  catch { await server.fundAddress(key.publicKey()); }
  localStorage.setItem("prova-fees", key.secret());
  return (payer = key);
}
const passkey = who => who.startsWith("C");
const kit = () => import("./passkey/index.js");

export async function connectPasskey() {
  return (await kit()).open(async text => {
    const { func, auth } = TransactionBuilder.fromXDR(text, passphrase).operations[0], fees = await sponsor();
    return (await submit(await prepare(Operation.invokeHostFunction({ func, auth }), fees.publicKey()), fees)).hash;
  });
}

/** The wallet signs its part of the call, and the fee account sends it. */
async function sendForPasskey(op, who) {
  const fees = await sponsor(), from = fees.publicKey(), draft = await prepare(op, from), { func, auth = [] } = draft.operations[0];
  const signed = [];
  for (const a of auth) {
    const mine = a.credentials.type !== "sorobanCredentialsSourceAccount";
    signed.push(mine ? xdr.SorobanAuthorizationEntry.fromXDR(await (await kit()).signEntry(a.toXDR("base64")), "base64") : a);
  }
  // Simulated again with the signature, because checking a passkey costs more than the first run assumed.
  return submit(await prepare(Operation.invokeHostFunction({ func, auth: signed }), from), fees);
}

export async function connect() {
  if (!(await isConnected()).isConnected) throw Error("Freighter is not installed in this browser. Install it from freighter.app, then try again.");
  const a = await requestAccess(); if (a.error) throw Error("The wallet did not share an address.");
  const n = await getNetworkDetails(); if (n.networkPassphrase !== passphrase) throw Error("Switch Freighter to Testnet, then connect again.");
  return a.address;
}

const sign = async (text, who) => {
  if ((await getAddress()).address !== who) throw Error("The wallet changed to another account. Connect again.");
  const s = await signTransaction(text, { networkPassphrase: passphrase, address: who });
  if (s.error) throw Error("The wallet did not sign.");
  return s.signedTxXdr;
};

export const errors = { 1: "These rules do not work together.", 2: "This account is not a reviewer of this Gate.", 3: "There is no proposal with that number.", 4: "This proposal is already closed.", 5: "You already approved this.", 6: "It still needs approvals.", 7: "The waiting time is not over.", 8: "This proposal has expired.", 9: "A contract no longer runs the code this proposal replaces.", 10: "A step would bring different code than was approved.", 11: "These steps are not accepted." };
const plain = e => { const n = /Error\(Contract, #(\d+)\)/.exec(e)?.[1]; return Error(errors[n] ?? "The network refused it: " + String(e).split("\n")[0].slice(0, 160)); };

export async function prepare(op, who) {
  const tx = new TransactionBuilder(await server.getAccount(who), { fee: BASE_FEE, networkPassphrase: passphrase }).addOperation(op).setTimeout(180).build();
  const sim = await server.simulateTransaction(tx);
  if (rpc.Api.isSimulationError(sim)) throw plain(sim.error);
  if (rpc.Api.isSimulationRestore(sim)) throw Error("Part of this contract's data is archived and has to be restored first.");
  return rpc.assembleTransaction(tx, sim).build();
}

const send = async (op, who) => (passkey(who) ? sendForPasskey(op, who) : submit(await prepare(op, who), who));

/** `by` is the fee account's key, or the address Freighter signs for. */
async function submit(tx, by) {
  if (typeof by === "string") tx = TransactionBuilder.fromXDR(await sign(tx.toXDR(), by), passphrase); else tx.sign(by);
  const sent = await server.sendTransaction(tx);
  if (sent.status === "ERROR" || sent.status === "TRY_AGAIN_LATER") throw Error("The network did not accept the transaction. Try again.");
  const got = await server.pollTransaction(sent.hash, { attempts: 40 });
  if (got.status !== "SUCCESS") throw Error(got.status === "FAILED" ? "The transaction failed. Nothing changed." : "The network has not confirmed it yet. Reload in a moment.");
  return { hash: sent.hash, value: got.returnValue && scValToNative(got.returnValue) };
}

export const ops = {
  approve: (gate, who, id) => new Contract(gate).call("approve", addr(who), xdr.ScVal.scvU32(id)),
  cancel: (gate, who, id) => new Contract(gate).call("cancel", addr(who), xdr.ScVal.scvU32(id)),
  apply: (gate, who, id) => new Contract(gate).call("apply", xdr.ScVal.scvU32(id)),
  propose: (gate, who, steps, report, link) => new Contract(gate).call("propose", addr(who),
    xdr.ScVal.scvVec(steps.map(s => struct({ contract: addr(s.contract), function: sym("upgrade"), args: xdr.ScVal.scvVec(s.args), before: bytes(s.before), after: bytes(s.after) }))),
    bytes(report), xdr.ScVal.scvString(link)),
  contract: (who, hash, constructorArgs) => Operation.createCustomContract({ address: Address.fromString(who), wasmHash: Uint8Array.from(hash.match(/../g), h => parseInt(h, 16)), constructorArgs }),
  gate: (who, hash, r) => ops.contract(who, hash, [struct({
    reviewers: xdr.ScVal.scvVec(r.reviewers.map(addr)), approvals: xdr.ScVal.scvU32(r.approvals), delay: nativeToScVal(r.delay, { type: "u64" }), window: nativeToScVal(r.window, { type: "u64" }) })]),
  upload: (who, wasm) => Operation.uploadContractWasm({ wasm }),
};
export const act = async (name, who, ...rest) => {
  if ((name === "gate" || name === "upload") && passkey(who)) { const f = await sponsor(); return submit(await prepare(ops[name](f.publicKey(), ...rest), f.publicKey()), f); }
  return send(name === "gate" || name === "upload" ? ops[name](who, ...rest) : ops[name](rest[0], who, ...rest.slice(1)), who);
};

/** A Gate of one's own with two demo contracts and an open proposal. The fee account plays the colleague who proposed it. */
export async function practice(who, hash, say) {
  const mate = await sponsor(), from = mate.publicKey(), run = async op => submit(await prepare(op, from), mate);
  say("Creating your Gate. 1 of 4."); const gate = String((await run(ops.gate(from, hash.gate, { reviewers: [who, from], approvals: 2, delay: 0, window: 86400 }))).value);
  say("Creating a pool. 2 of 4."); const pool = String((await run(ops.contract(from, hash.pool1, [addr(gate)]))).value);
  say("Creating its token. 3 of 4."); const token = String((await run(ops.contract(from, hash.token1, [addr(gate), addr(pool)]))).value);
  say("A colleague proposes the upgrade. 4 of 4.");
  const steps = [{ contract: pool, before: hash.pool1, after: hash.pool2, args: [bytes(hash.pool2)] }, { contract: token, before: hash.token1, after: hash.token2, args: [bytes(hash.token2)] }];
  await run(ops.propose(gate, from, steps, "00".repeat(32), ""));
  return { gate, pool, token };
}

/** Arguments for a contract's own `upgrade`: the new code, and the Gate wherever it asks who is upgrading. */
export async function upgradeArgs(id, after, gate) {
  const spec = contract.Spec.fromWasm(await server.getContractWasmByContractId(id));
  let f; try { f = spec.getFunc("upgrade"); } catch { throw Error(`${id.slice(0, 5)}...${id.slice(-4)} has no function called upgrade, so this page cannot write its step.`); }
  return f.inputs.map(i => {
    const t = i.type.type;
    if (t === "scSpecTypeBytesN") return bytes(after);
    if (t === "scSpecTypeAddress") return addr(gate);
    throw Error(`upgrade on ${id.slice(0, 5)}...${id.slice(-4)} also wants "${i.name}". Use the command line for this one.`);
  });
}
export async function onNetwork(hash) { try { await server.getContractWasmByHash(hash, "hex"); return true; } catch { return false; } }
