// Shared by the smoke tests: waits, from Node, for a condition evaluated in
// the page, in place of Playwright's `page.waitForFunction`. That one
// evaluates its predicate as a string while it polls, and the interface's
// Content-Security-Policy (no 'unsafe-eval', D61) refuses it; `evaluate` is
// not subject to it. Same arguments: the predicate, its argument and
// `{ timeout }` (30 s by default), plus `what` for the error.

async function until(page, predicate, arg, { timeout = 30000, what = 'the page' } = {}) {
  const deadline = Date.now() + timeout;
  for (;;) {
    // A navigation in progress destroys the context: try again.
    if (await page.evaluate(predicate, arg).catch(() => false)) return;
    if (Date.now() > deadline) throw new Error(`timed out after ${timeout} ms waiting for ${what}`);
    await page.waitForTimeout(100);
  }
}

module.exports = { until };
