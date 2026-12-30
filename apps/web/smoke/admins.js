// Browser smoke test of appointing and removing admins (E18-4, D101), on the
// mounted page against the real server, at the width of a computer
// (1280 × 800) and of a phone (390 × 844).
//
// The owner appoints an admin from the menu of their row, by keyboard: the
// dialog says what the person will be able to do and Escape gives the focus
// back. The new admin sees the team code, is offered only to stop being
// admin on their own row, and appoints a second person. That one removes the
// first while their page is open: their next change is refused, and the page
// reloads without the team code, the filter, the emails of others or the
// actions. Then the second one steps down. On the phone the controls of the
// dialogs are at least 44 px high and the page never scrolls sideways.
//
// Needs a server on a new, empty database, serving the built interface:
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
//   node apps/web/smoke/admins.js <folder for the screenshots>
//
// It founds the organization itself, so it runs once per database. It sends
// 11 requests without a session from one address, under the 20 a minute the
// server allows (D28).
//
// The stories it walks, read by `apps/web/tests/mvp_traceability.rs` (D58):
// Covers: E18-4
const { chromium } = require('playwright');
const { until } = require('./until');

const BASE = 'http://127.0.0.1:8080';
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const PASSWORD = 'Clave-segura-1';

const dialog = (page) => page.locator('dialog[open]');
const row = (page, username) => page.locator('tbody tr', { has: page.locator(`th.name:text("${username}")`) });
const more = (page, username) => page.getByRole('button', { name: `Acciones de ${username}`, exact: true });
const items = async (page) => (await page.locator('.menu.row [role=menuitem]').allInnerTexts()).map((text) => text.trim());
const focused = (page) => page.evaluate(() => {
  const el = document.activeElement;
  return el?.getAttribute('aria-label') || el?.textContent.trim() || '';
});

async function noPageScroll(page, tag, where) {
  const wide = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
  check(!wide, `${tag}: the page does not scroll sideways ${where}`);
}

// What is meant for a finger is at least 44 px high.
async function checkTargets(page, tag, selector, where) {
  const small = await page.$$eval(selector, (controls) => controls
    .map((el) => ({ what: el.id || el.className || el.textContent.trim(), height: el.getBoundingClientRect().height }))
    .filter(({ height }) => height < 43.5)
    .map(({ what, height }) => `${what} ${Math.round(height)}`));
  check(small.length === 0, `${tag}: ${where} at least 44 px high (${small.join(', ')})`);
}

// The dialog is named by its title and described by its explanation.
async function checkDialog(page, tag, title, lead, button) {
  await page.waitForSelector('dialog[open] button[type=submit]');
  const said = await page.evaluate(() => {
    const open = document.querySelector('dialog[open]');
    const text = (attribute) => document.getElementById(open.getAttribute(attribute))?.textContent.trim() || '';
    return { title: text('aria-labelledby'), lead: text('aria-describedby') };
  });
  check(said.title === title, `${tag}: the dialog is named «${title}» (${said.title})`);
  check(said.lead.includes(lead), `${tag}: and says what changes (${said.lead})`);
  const label = (await dialog(page).locator('button[type=submit]').innerText()).trim();
  check(label === button, `${tag}: its main button says «${button}» (${label})`);
  if (tag === 'phone') await checkTargets(page, tag, 'dialog[open] button', `the controls of «${title}» are`);
  await noPageScroll(page, tag, `with «${title}» open`);
}

async function confirm(page) {
  await dialog(page).locator('button[type=submit]').click();
  await page.waitForSelector('dialog[open]', { state: 'detached' });
  await page.waitForLoadState('networkidle');
}

async function says(page, words) {
  const found = await page.locator('.status', { hasText: words }).waitFor({ timeout: 10000 }).then(() => true, () => false);
  check(found, `the page says «${words}»`);
}

async function choose(page, username, option) {
  await more(page, username).click();
  await page.getByRole('menuitem', { name: option, exact: true }).click();
}

async function people(page) {
  await page.goto(`${BASE}/organization`);
  await page.waitForSelector('tbody tr');
  await page.waitForLoadState('networkidle');
}

// The page of someone who no longer manages the people.
async function checkNotManaging(page, tag, who, others) {
  await until(page, () => !document.querySelector('.codebox'));
  await page.waitForLoadState('networkidle');
  check(await page.locator('.codebox').count() === 0, `${tag}: ${who} no longer sees the team code`);
  check(await page.locator('.filters').count() === 0, `${tag}: nor the filter by status`);
  check(await page.locator('.more').count() === 0, `${tag}: nor any action on the rows`);
  const rows = (await page.locator('tbody').innerText());
  check(others.every((other) => !rows.includes(`${other}@example.com`)), `${tag}: nor the emails of the others`);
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
      check(response.status() === 201 || response.status() === 200, `${tag}: ${username} signs in (${response.status()})`);
      const page = await context.newPage();
      page.on('pageerror', (e) => errors.push(e.message));
      // Anything the Content-Security-Policy refused (D61).
      page.on('console', (m) => { if (/Content Security Policy/.test(m.text())) errors.push(m.text()); });
      return page;
    };

    const owner = await signedIn('lucia.m');
    r = await owner.context().request.get(`${BASE}/api/v1/organizations/${org}/team-code`);
    const teamCode = (await r.json()).team_code;
    const first = tag === 'computer' ? 'ana.pc' : 'ana.movil';
    const second = tag === 'computer' ? 'beto.pc' : 'beto.movil';
    for (const username of [first, second]) {
      r = await api.request.post(`${BASE}/api/v1/accounts`, { data: {
        team_code: teamCode, username, email: `${username}@example.com`, password: PASSWORD,
      } });
      check(r.status() === 201, `${tag}: ${username} signs up with the team code (${r.status()})`);
    }

    // The owner appoints the first one, by keyboard.
    await people(owner);
    check(await more(owner, 'lucia.m').count() === 0, `${tag}: the owner's row has no menu`);
    await more(owner, first).focus();
    await owner.keyboard.press('Enter');
    await owner.waitForSelector('.menu.row [role=menuitem]:focus');
    check(same(await items(owner), ['Código de un solo uso', 'Nombrar admin', 'Transferir la propiedad', 'Expulsar de Taller Norte']),
      `${tag}: the menu of a member offers to appoint them (${await items(owner)})`);
    await owner.screenshot({ path: `${OUT}/${tag}-admins-menu.png` });
    await owner.keyboard.press('Escape');
    await owner.waitForSelector('.menu.row', { state: 'detached' });
    check(await focused(owner) === `Acciones de ${first}`, `${tag}: Escape on the menu gives the focus back to its button`);
    await owner.keyboard.press('Enter');
    await owner.waitForSelector('.menu.row [role=menuitem]:focus');
    await owner.keyboard.press('ArrowDown');
    check(await focused(owner) === 'Nombrar admin', `${tag}: the arrow moves to «Nombrar admin»`);
    await owner.keyboard.press('Enter');
    await checkDialog(owner, tag, `Nombrar admin a ${first}`, 'nombrar y quitar admins y configurar', 'Nombrar admin');
    await owner.screenshot({ path: `${OUT}/${tag}-admins-appoint.png` });
    await owner.keyboard.press('Escape');
    await owner.waitForSelector('dialog[open]', { state: 'detached' });
    check(await focused(owner) === `Acciones de ${first}`, `${tag}: Escape on the dialog gives the focus back to the row`);
    await choose(owner, first, 'Nombrar admin');
    await confirm(owner);
    await says(owner, `${first} ya es admin.`);
    // The notice comes first; the list, once it is loaded again.
    const listed = await row(owner, first).filter({ hasText: 'Admin' }).waitFor({ timeout: 10000 }).then(() => true, () => false);
    check(listed, `${tag}: ${first} is listed as admin`);
    await owner.screenshot({ path: `${OUT}/${tag}-admins-appointed.png`, fullPage: true });

    // The new admin sees the team code and appoints the second one.
    const ana = await signedIn(first);
    await people(ana);
    await ana.waitForSelector('.codebox .code-value');
    check(await ana.locator('.codebox').count() === 1, `${tag}: ${first} sees the team code`);
    await more(ana, first).click();
    check(same(await items(ana), ['Dejar de ser admin']), `${tag}: their own row only offers to stop (${await items(ana)})`);
    await ana.keyboard.press('Escape');
    await choose(ana, second, 'Nombrar admin');
    await checkDialog(ana, tag, `Nombrar admin a ${second}`, '(también a ti)', 'Nombrar admin');
    await confirm(ana);
    await says(ana, `${second} ya es admin.`);

    // The second one removes the first, whose page stays open.
    const beto = await signedIn(second);
    await people(beto);
    await beto.waitForSelector('.codebox .code-value');
    await more(beto, first).click();
    check((await items(beto)).includes('Quitar como admin'), `${tag}: the menu of an admin offers to remove them`);
    await beto.getByRole('menuitem', { name: 'Quitar como admin', exact: true }).click();
    await checkDialog(beto, tag, `Quitar a ${first} como admin`, 'Si conserva el código del equipo', 'Quitar como admin');
    await beto.screenshot({ path: `${OUT}/${tag}-admins-remove.png` });
    await confirm(beto);
    await says(beto, `${first} ya no es admin.`);

    // The stale page tries to act: refused, and refreshed.
    await choose(ana, second, 'Quitar como admin');
    await confirm(ana);
    await says(ana, 'Tu papel ya no te deja hacer esto.');
    await checkNotManaging(ana, tag, first, ['lucia.m', second]);
    await noPageScroll(ana, tag, 'once the admin things are gone');
    await ana.screenshot({ path: `${OUT}/${tag}-admins-removed.png`, fullPage: true });
    r = await owner.context().request.get(`${BASE}/api/v1/organizations/${org}/members`);
    const roles = Object.fromEntries((await r.json()).members.map((m) => [m.username, m.role]));
    check(roles[first] === 'member' && roles[second] === 'admin', `${tag}: the refused change did nothing (${JSON.stringify(roles)})`);

    // The second one steps down.
    await choose(beto, second, 'Dejar de ser admin');
    await checkDialog(beto, tag, 'Dejar de ser admin', 'no podrás deshacer este cambio', 'Dejar de ser admin');
    await beto.screenshot({ path: `${OUT}/${tag}-admins-step-down.png` });
    await confirm(beto);
    await says(beto, 'Ya no eres admin.');
    await checkNotManaging(beto, tag, second, ['lucia.m', first]);
    await noPageScroll(beto, tag, 'after stepping down');
    await beto.screenshot({ path: `${OUT}/${tag}-admins-stepped-down.png`, fullPage: true });
    await beto.reload();
    await beto.waitForSelector('tbody tr');
    await checkNotManaging(beto, tag, `${second}, after a reload,`, ['lucia.m', first]);

    check(errors.length === 0, `${tag}: no errors on the page (${errors.join('; ')})`);
    for (const context of contexts) await context.close();
  }

  await browser.close();
  console.log(failures.length ? `${failures.length} failed` : 'all passed');
  process.exit(failures.length ? 1 : 0);
})().catch((error) => { console.error(error); process.exit(1); });
