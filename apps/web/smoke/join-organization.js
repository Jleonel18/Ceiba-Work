// Browser smoke test of joining another organization with its team code
// (E18-2, D105), on the mounted page against the real server, at the width
// of a computer (1280 × 800) and of a phone (390 × 844).
//
// From the person's menu, by keyboard, a member opens the window: it warns
// about the email and the forgotten password, Escape gives the focus back
// and a wrong code is explained. With the right one the new organization
// opens and a project is created in it; its owner sees the person among its
// members. Someone expelled from their only organization joins the other
// from the screen that says so, without the warning about two, and its own
// code does not let them back in. On the phone the controls are at least
// 44 px high and the page never scrolls sideways.
//
// Needs a server on a new, empty PostgreSQL database, serving the built
// interface, and `psql`: nothing founds a second organization yet (E18-1),
// so it is written in the database.
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
//   CEIBA_SMOKE_DATABASE_URL=postgres://… node apps/web/smoke/join-organization.js <folder for the screenshots>
//
// It founds the organization itself, so it runs once per database.
//
// The stories it walks, read by `apps/web/tests/mvp_traceability.rs` (D58):
// Covers: E18-2
const { execFileSync } = require('node:child_process');
const { chromium } = require('playwright');

const BASE = 'http://127.0.0.1:8080';
const OUT = process.argv[2] || '.';
const DATABASE = process.env.CEIBA_SMOKE_DATABASE_URL;
if (!DATABASE) { console.error('CEIBA_SMOKE_DATABASE_URL is not set'); process.exit(1); }
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };
const PASSWORD = 'Clave-segura-1';
const SOUTH = '0190f000-0000-7000-8000-000000000001';
const SOUTH_CODE = 'BBBB-CCCC-DDDD';

const seen = (locator) => locator.waitFor({ timeout: 10000 }).then(() => true, () => false);
const focused = (page) => page.evaluate(() => document.activeElement?.className || document.activeElement?.tagName);
// On a phone its name is in the menu button but not drawn.
const opened = (page, name) => page.locator('.who .label', { hasText: name })
  .waitFor({ state: 'attached', timeout: 10000 }).then(() => true, () => false);
const code = (page) => page.locator('dialog[open] #org-code');

async function noPageScroll(page, tag, where) {
  const wide = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
  check(!wide, `${tag}: the page does not scroll sideways ${where}`);
}

async function checkTargets(page, tag, selector) {
  const small = await page.$$eval(selector, (controls) => controls
    .map((el) => ({ what: el.className || el.textContent.trim(), height: el.getBoundingClientRect().height }))
    .filter(({ height }) => height < 43.5)
    .map(({ what, height }) => `${what} ${Math.round(height)}`));
  check(small.length === 0, `${tag}: ${selector} at least 44 px high (${small.join(', ')})`);
}

(async () => {
  const browser = await chromium.launch();
  const api = await browser.newContext();
  let r = await api.request.post(`${BASE}/api/v1/organizations`, { data: {
    organization_name: 'Taller Norte', username: 'lucia.m', email: 'lucia.m@example.com', password: PASSWORD,
  } });
  check(r.status() === 201, `found the organization (${r.status()})`);
  const north = (await r.json()).organization_id;
  const lucia = await browser.newContext();
  await lucia.request.post(`${BASE}/api/v1/sessions`, { data: { username: 'lucia.m', password: PASSWORD } });
  r = await lucia.request.get(`${BASE}/api/v1/organizations/${north}/team-code`);
  const { team_code } = await r.json();
  const signUp = async (username) => {
    const response = await api.request.post(`${BASE}/api/v1/accounts`, { data: {
      team_code, username, email: `${username}@example.com`, password: PASSWORD,
    } });
    check(response.status() === 201, `${username} signs up (${response.status()})`);
  };
  // The other organization, of an owner who is expelled from the first one.
  await signUp('sara.d');
  execFileSync('psql', ['-q', '-v', 'ON_ERROR_STOP=1', DATABASE, '-c', `
    INSERT INTO organization (id, name, team_code, revision, created_at, updated_at)
    VALUES ('${SOUTH}', 'Taller Sur', '${SOUTH_CODE}', 1, now(), now());
    INSERT INTO organization_member (organization_id, account_id, role, revision, created_at, updated_at)
    SELECT '${SOUTH}', id, 'owner', 1, now(), now() FROM account WHERE username = 'sara.d';`]);
  const expel = async (username) => {
    const response = await lucia.request.post(`${BASE}/api/v1/organizations/${north}/members/${username}/expulsion`);
    check(response.ok(), `${username} is expelled (${response.status()})`);
  };
  await expel('sara.d');

  for (const [tag, options] of [
    ['computer', { viewport: { width: 1280, height: 800 }, locale: 'es-ES' }],
    ['phone', { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, locale: 'es-ES' }],
  ]) {
    const errors = [];
    const contexts = [];
    const signedIn = async (username) => {
      const context = await browser.newContext(options);
      contexts.push(context);
      const response = await context.request.post(`${BASE}/api/v1/sessions`, { data: { username, password: PASSWORD } });
      check(response.ok(), `${tag}: ${username} signs in (${response.status()})`);
      const page = await context.newPage();
      page.on('pageerror', (e) => errors.push(e.message));
      page.on('console', (m) => { if (/Content Security Policy/.test(m.text())) errors.push(m.text()); });
      return page;
    };

    const member = `ana.${tag}`;
    await signUp(member);
    const ana = await signedIn(member);
    await ana.goto(`${BASE}/account`);
    const openWindow = async () => {
      await ana.locator('.who').focus();
      await ana.keyboard.press('Enter');
      const option = ana.getByRole('menuitem', { name: 'Unirse a otra organización' });
      await option.waitFor();
      if (tag === 'phone') await checkTargets(ana, tag, '.menu.person [role^=menuitem]');
      await option.focus();
      await ana.keyboard.press('Enter');
      await code(ana).waitFor();
    };
    await openWindow();
    const window = ana.locator('dialog[open]');
    check(await seen(window.getByText('verán tu correo')), `${tag}: the window says who will see the email`);
    check(await seen(window.getByText('Mientras pertenezcas a dos organizaciones')), `${tag}: and what happens with a forgotten password`);
    check(await code(ana).evaluate((el) => el === document.activeElement), `${tag}: the code has the focus`);
    if (tag === 'phone') await checkTargets(ana, tag, 'dialog[open] button, dialog[open] input');
    await noPageScroll(ana, tag, 'with the window');
    await ana.screenshot({ path: `${OUT}/${tag}-join-organization.png` });
    await ana.keyboard.press('Escape');
    await ana.waitForSelector('dialog[open]', { state: 'detached' });
    check(await focused(ana) === 'who', `${tag}: Escape gives the focus back (${await focused(ana)})`);

    await openWindow();
    await code(ana).fill('AAAA-BBBB-CCCC');
    await ana.keyboard.press('Enter');
    check(await seen(window.getByText('El código no es correcto.')), `${tag}: a wrong code is explained`);
    await ana.screenshot({ path: `${OUT}/${tag}-join-organization-wrong.png` });
    await code(ana).fill('bbbbccccdddd');
    await ana.keyboard.press('Enter');
    await ana.waitForSelector('dialog[open]', { state: 'detached' });
    check(await opened(ana, 'Taller Sur'), `${tag}: the new organization opens`);
    check(new URL(ana.url()).pathname === '/projects', `${tag}: on its projects (${ana.url()})`);
    await ana.screenshot({ path: `${OUT}/${tag}-join-organization-done.png` });
    await noPageScroll(ana, tag, 'in the new organization');
    r = await ana.context().request.post(`${BASE}/api/v1/organizations/${SOUTH}/projects`, { data: { name: 'Sitio', key: tag === 'phone' ? 'MOVIL' : 'WEB', template: 'kanban' } });
    check(r.status() === 201, `${tag}: and they create a project in it (${r.status()})`);

    const sara = await signedIn('sara.d');
    await sara.goto(`${BASE}/organization`);
    check(await seen(sara.locator('tbody tr', { hasText: `${member}@example.com` })), `${tag}: its owner sees them, with their email`);

    // Expelled from the only one.
    const gone = `leo.${tag}`;
    await signUp(gone);
    await expel(gone);
    const leo = await signedIn(gone);
    await leo.goto(`${BASE}/projects`);
    const join = leo.getByRole('button', { name: 'Unirse a otra organización' });
    check(await seen(join), `${tag}: whoever was expelled is offered to join another`);
    await noPageScroll(leo, tag, 'in the screen of the expelled');
    if (tag === 'phone') await checkTargets(leo, tag, '.out section button');
    await leo.screenshot({ path: `${OUT}/${tag}-join-organization-expelled.png` });
    await join.click();
    await code(leo).waitFor();
    check(await leo.getByText('Mientras pertenezcas a dos organizaciones').count() === 0, `${tag}: without the warning about two`);
    await code(leo).fill(team_code);
    await leo.keyboard.press('Enter');
    check(await seen(leo.getByText('Te expulsaron de esa organización.')), `${tag}: the code of the one that expelled them does not work`);
    await code(leo).fill(SOUTH_CODE);
    await leo.keyboard.press('Enter');
    check(await seen(leo.locator('.who')), `${tag}: the other one lets them in`);
    await leo.reload();
    check(await seen(leo.locator('.who')), `${tag}: also after reloading`);

    check(errors.length === 0, `${tag}: no errors on the page (${errors.join('; ')})`);
    for (const context of contexts) await context.close();
  }
  await browser.close();
  console.log(failures.length ? `${failures.length} failed` : 'all passed');
  process.exit(failures.length ? 1 : 0);
})().catch((error) => { console.error(error); process.exit(1); });
