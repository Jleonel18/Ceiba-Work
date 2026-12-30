// Browser smoke test of deactivating and reactivating one's own account
// (E1-10, D103), on the mounted page against the real server, at the width
// of a computer (1280 × 800) and of a phone (390 × 844).
//
// The owner is told to transfer the ownership first, with a link to where it
// is done. A member opens the window at the end of «Mi cuenta» by keyboard,
// Escape gives the focus back, a wrong password is said on its field, and
// the right one signs them out here and on another browser. The owner sees
// them as «Desactivada», with only «Expulsar» in their menu. Signing in
// offers to reactivate the account, and that lets them in. On the phone the
// controls are at least 44 px high and the page never scrolls sideways.
//
// Needs a server on a new, empty database, serving the built interface:
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
//   node apps/web/smoke/deactivation.js <folder for the screenshots>
//
// It founds the organization itself, so it runs once per database. It sends
// 13 requests without a session from one address, under the 20 a minute the
// server allows (D28).
//
// The stories it walks, read by `apps/web/tests/mvp_traceability.rs` (D58):
// Covers: E1-10
const { chromium } = require('playwright');

const BASE = 'http://127.0.0.1:8080';
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };
const PASSWORD = 'Clave-segura-1';

const dialog = (page) => page.locator('dialog[open]');
const row = (page, username) => page.locator('tbody tr', { has: page.locator(`th.name:text("${username}")`) });
const focused = (page) => page.evaluate(() => document.activeElement?.textContent.trim() || '');
const appears = (locator) => locator.waitFor({ timeout: 30000 }).then(() => true, () => false);

async function noPageScroll(page, tag, where) {
  const wide = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
  check(!wide, `${tag}: the page does not scroll sideways ${where}`);
}

// What is meant for a finger is at least 44 px high.
async function checkTargets(page, tag, selector, where) {
  if (tag !== 'phone') return;
  const small = await page.$$eval(selector, (controls) => controls
    .map((el) => ({ what: el.id || el.className || el.textContent.trim(), height: el.getBoundingClientRect().height }))
    .filter(({ height }) => height < 43.5)
    .map(({ what, height }) => `${what} ${Math.round(height)}`));
  check(small.length === 0, `${tag}: ${where} at least 44 px high (${small.join(', ')})`);
}

(async () => {
  const browser = await chromium.launch();

  const api = await browser.newContext();
  let r = await api.request.post(`${BASE}/api/v1/organizations`, { data: {
    organization_name: 'Taller Norte', username: 'lucia.m', email: 'lucia.m@example.com', password: PASSWORD,
  } });
  check(r.status() === 201, `found the organization (${r.status()})`);
  const org = (await r.json()).organization_id;

  for (const [tag, options] of [
    ['computer', { viewport: { width: 1280, height: 800 }, locale: 'es-ES' }],
    ['phone', { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, locale: 'es-ES' }],
  ]) {
    const errors = [];
    const contexts = [];
    // A browser of its own for one person, signed in.
    const signedIn = async (username) => {
      const context = await browser.newContext(options);
      contexts.push(context);
      const response = await context.request.post(`${BASE}/api/v1/sessions`, { data: { username, password: PASSWORD } });
      check(response.ok(), `${tag}: ${username} signs in (${response.status()})`);
      const page = await context.newPage();
      page.on('pageerror', (e) => errors.push(e.message));
      // Anything the Content-Security-Policy refused (D61).
      page.on('console', (m) => { if (/Content Security Policy/.test(m.text())) errors.push(m.text()); });
      return page;
    };

    // The owner has something to do first.
    const owner = await signedIn('lucia.m');
    await owner.goto(`${BASE}/account`);
    const section = owner.locator('.deactivate');
    check(await appears(section.getByText('Eres owner de Taller Norte.')), `${tag}: the owner reads what to transfer first`);
    check(await section.getByRole('button').count() === 0, `${tag}: and has no button to deactivate`);
    await checkTargets(owner, tag, '.deactivate a.btn', 'the link to «Organización» is');
    await section.scrollIntoViewIfNeeded();
    await owner.screenshot({ path: `${OUT}/${tag}-deactivation-owner.png` });
    await section.getByRole('link', { name: 'Ir a Organización' }).click();
    check(await appears(row(owner, 'lucia.m')), `${tag}: the link leads to «Organización»`);

    r = await owner.context().request.get(`${BASE}/api/v1/organizations/${org}/team-code`);
    const teamCode = (await r.json()).team_code;
    const username = tag === 'computer' ? 'ana.pc' : 'ana.movil';
    r = await api.request.post(`${BASE}/api/v1/accounts`, { data: {
      team_code: teamCode, username, email: `${username}@example.com`, password: PASSWORD,
    } });
    check(r.status() === 201, `${tag}: ${username} signs up with the team code (${r.status()})`);

    // The window, by keyboard.
    const ana = await signedIn(username);
    const other = await signedIn(username);
    await ana.goto(`${BASE}/account`);
    const button = ana.locator('.deactivate').getByRole('button', { name: 'Desactivar mi cuenta' });
    await button.focus();
    await ana.keyboard.press('Enter');
    check(await appears(dialog(ana)), `${tag}: the window opens`);
    await noPageScroll(ana, tag, 'with the window open');
    await checkTargets(ana, tag, 'dialog[open] button:not(.eye), dialog[open] input', 'the controls of the window are');
    await ana.screenshot({ path: `${OUT}/${tag}-deactivation-window.png` });
    await ana.keyboard.press('Escape');
    await ana.waitForSelector('dialog[open]', { state: 'detached' });
    check(await focused(ana) === 'Desactivar mi cuenta', `${tag}: Escape gives the focus back to the button`);

    await button.click();
    const password = dialog(ana).locator('#deactivation-password');
    await password.fill('no-es-esta');
    await password.press('Enter');
    check(await appears(dialog(ana).locator('#deactivation-password-msg .err')), `${tag}: a wrong password is said on its field`);
    await ana.screenshot({ path: `${OUT}/${tag}-deactivation-wrong.png` });
    await password.fill(PASSWORD);
    await password.press('Enter');
    check(await appears(ana.getByText('Desactivaste tu cuenta.')), `${tag}: the right one signs them out, saying so`);
    await ana.screenshot({ path: `${OUT}/${tag}-deactivation-done.png` });
    r = await other.context().request.get(`${BASE}/api/v1/me`);
    check(r.status() === 401, `${tag}: their other browser is out too (${r.status()})`);

    // The owner sees it.
    await owner.goto(`${BASE}/organization`);
    check(await appears(row(owner, username).filter({ hasText: 'Desactivada' })), `${tag}: the owner sees them as «Desactivada»`);
    await owner.getByRole('button', { name: `Acciones de ${username}`, exact: true }).click();
    const items = (await owner.locator('.menu.row [role=menuitem]').allInnerTexts()).map((text) => text.trim());
    check(JSON.stringify(items) === JSON.stringify(['Expulsar de Taller Norte']), `${tag}: and may only expel them (${items})`);
    await owner.screenshot({ path: `${OUT}/${tag}-deactivation-organization.png` });

    // Back.
    await ana.fill('#username', username);
    await ana.fill('#password', PASSWORD);
    await ana.keyboard.press('Enter');
    const back = ana.getByRole('button', { name: 'Reactivar y entrar' });
    check(await appears(back), `${tag}: signing in offers to reactivate the account`);
    await checkTargets(ana, tag, '.reactivate', '«Reactivar y entrar» is');
    await noPageScroll(ana, tag, 'with the offer');
    await ana.screenshot({ path: `${OUT}/${tag}-deactivation-offer.png`, fullPage: true });
    await back.click();
    check(await appears(ana.getByRole('heading', { name: 'Proyectos', exact: true })), `${tag}: and lets them in`);
    r = await other.context().request.get(`${BASE}/api/v1/me`);
    check(r.status() === 401, `${tag}: the session closed before does not come back (${r.status()})`);
    await owner.reload();
    check(await appears(row(owner, username).filter({ hasText: 'Activo' })), `${tag}: the owner sees them active again`);

    check(errors.length === 0, `${tag}: no errors on the page (${errors.join('; ')})`);
    for (const context of contexts) await context.close();
  }

  await browser.close();
  console.log(failures.length ? `${failures.length} failed` : 'all passed');
  process.exit(failures.length ? 1 : 0);
})().catch((error) => { console.error(error); process.exit(1); });
