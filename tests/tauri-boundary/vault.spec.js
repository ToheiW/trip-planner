import assert from "node:assert/strict";

async function runHarnessAction(name) {
  const harness = await browser.$("#tauri-boundary-harness");
  await harness.waitForExist();

  const button = await browser.$(`#tauri-boundary-${name}`);
  const result = await browser.$("#tauri-boundary-result");
  await button.click();
  await browser.waitUntil(
    async () => (await result.getAttribute("data-status")) !== "running",
  );

  assert.equal(await result.getAttribute("data-status"), "done");
  return JSON.parse(await result.getText());
}

describe("Vault commands through the Tauri IPC boundary", () => {
  let trip;

  before(async () => {
    await browser.switchToWindow("main");
    if ((await browser.getUrl()) === "about:blank") {
      await browser.url("tauri://localhost");
    }
  });

  it("accepts a frontend mutation payload and serializes the Trip response", async () => {
    trip = await runHarnessAction("mutation");

    assert.equal(trip.title, "Boundary Trip");
    assert.equal(trip.startDate, "2030-04-12");
    assert.equal(trip.dayCount, 2);
    assert.equal(typeof trip.cameraInitialized, "boolean");
  });

  it("returns a registered Trip snapshot with camel-case serialized fields", async () => {
    const snapshot = await runHarnessAction("snapshot");

    assert.deepEqual(snapshot.cards, []);
    assert.deepEqual(snapshot.groups, []);
    assert.equal(snapshot.scheduleDays.length, 2);
    assert.equal(snapshot.scheduleDays[0].tripId, trip.id);
    assert.equal(snapshot.scheduleDays[0].sections[0].isDefaultAllDay, true);
  });

  it("keeps an expected Vault failure meaningful and distinct from an IPC failure", async () => {
    const { vaultError, ipcError } = await runHarnessAction("errors");

    assert.match(vaultError, /Not found: Trip missing-trip not found/);
    assert.match(ipcError, /not_a_registered_command/i);
    assert.notEqual(vaultError, ipcError);
  });
});
