// Approving with a fingerprint: Passkey Kit makes a smart wallet, and a throwaway testnet account pays its fees.
// The kit brings its own, older Stellar SDK, so it is a package of its own and the two sides only exchange XDR text.
import { PasskeyKit } from "passkey-kit";
import { LocalStorageAdapter } from "passkey-kit/storage";
import { xdr } from "@stellar/stellar-sdk";

const rpcUrl = "https://soroban-testnet.stellar.org", networkPassphrase = "Test SDF Network ; September 2015";
const kit = new PasskeyKit({ rpcUrl, networkPassphrase, storage: new LocalStorageAdapter(), walletWasmHash: "97ce047884106b1c6c3bb40b8973cc48db1c4dad95c9e20462bf2c701daa764e" });
const last = "prova-passkey";

/** Opens the wallet this browser made before, or makes one. `submit` pays for its creation. */
export async function open(submit) {
  const keyId = localStorage.getItem(last);
  if (keyId) return (await kit.connectWallet({ keyId })).contractId;
  const made = await kit.createWallet("Prova", "Prova reviewer");
  const hash = await submit(typeof made.signedTx === "string" ? made.signedTx : made.signedTx.toXDR());
  await kit.confirmWalletCreation(made, hash);
  localStorage.setItem(last, made.keyIdBase64);
  return (await kit.connectWallet({ keyId: made.keyIdBase64 })).contractId;
}
export const signEntry = async text => (await kit.signAuthEntry(xdr.SorobanAuthorizationEntry.fromXDR(text, "base64"))).toXDR("base64");
