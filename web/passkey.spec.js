// The whole path with a virtual fingerprint reader, on the real testnet: sign in, rehearse, approve, apply, come back.
import { expect, test } from "@playwright/test";

test("a reviewer signs in with a fingerprint, approves and applies", async ({ page }) => {
  test.setTimeout(300_000);
  const cdp = await page.context().newCDPSession(page);
  await cdp.send("WebAuthn.enable");
  await cdp.send("WebAuthn.addVirtualAuthenticator", { options: { protocol: "ctap2", transport: "internal", hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true } });
  await page.goto("gate.html");
  await page.click("#practise");
  await page.click("[data-connect=passkey]");
  const me = page.locator("#wallet"), proposal = page.locator("#proposal");
  await expect(me).toHaveText(/^C[A-Z2-7]{4}\.\.\./, { timeout: 90_000 });
  await expect(proposal).toContainText("Needs 1 approval", { timeout: 120_000 });
  await expect(page.locator("[data-a=approve]")).toBeDisabled();
  await expect(page.locator(".todo .ok")).toHaveText([/Sign in/]);
  await page.click("[data-a=run]");
  await expect(proposal).toContainText("No break found", { timeout: 60_000 });
  await page.click("[data-a=approve]");
  await expect(proposal).toContainText("Ready to apply", { timeout: 60_000 });
  await page.click("[data-a=apply]");
  await expect(page.locator(".state")).toHaveText("Applied", { timeout: 60_000 });
  await expect(proposal.locator(".steps em")).toHaveText(["runs the new code", "runs the new code"]);
  await expect(page.locator(".todo .ok")).toHaveCount(4);
  await page.screenshot({ path: process.env.SHOT || "test-results/todo.png" });
  const before = await me.textContent();
  await page.reload();
  await page.click("#wallet");
  await page.click("[data-connect=passkey]");
  await expect(me).toHaveText(before, { timeout: 60_000 });
});
