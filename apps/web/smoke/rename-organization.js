// Browser smoke test of changing the name of the organization (E18-8,
// D108), on the mounted page against the real server, at the width of a
// computer (1280 × 800) and of a phone (390 × 844).
//
// The owner and an admin find «Cambiar nombre» in «Organización»; a member
// does not. By keyboard, the window opens with the name it has, Escape gives
// the focus back and an empty name is explained. Saving changes the title
// and the menu at once, and a member sees it on opening their menu. With an
// old name on screen, the admin is told the one it has now and may replace
// it, and the owner's stays without asking. On the phone the controls are at
// least 44 px high and the page never scrolls sideways.
//
// Needs a server on a new, empty PostgreSQL database, serving the built
// interface:
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
//   node apps/web/smoke/rename-organization.js <folder for the screenshots>
//
// It founds the organization itself, so it runs once per database.
//
// Covers: E18-8
const { chromium } = require('playwright');

const BASE = process.env.CEIBA_SMOKE_BASE || 'http://127.0.0.1:8080';
const API = `${BASE}/api/v1`;
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };
const PASSWORD = 'Clave-segura-1';

const seen = (locator) => locator.first().waitFor({ timeout: 20000 }).then(() => true, () => false);
const titled = (page, name) => seen(page.locator('h1').getByText(name, { exact: true }));
// On a phone its name is in the menu button but not drawn.
const working = (page, name) => page.locator('.who .label', { hasText: name })
  .waitFor({ state: 'attached', timeout: 20000 }).then(() => true, () => false);
const field = (page) => page.locator('dialog[open] #new-org-name');
const button = (page) => page.getByRole('button', { name: 'Cambiar nombre' });

async function noSideways(page, what) {
  const wide = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
  check(!wide, `${what}: the page does not scroll sideways`);
}

async function targets(page, tag, selector) {
  if (tag !== 'phone') return;
  const small = await page.$$eval(selector, (all) => all
    .filter((el) => el.getBoundingClientRect().height < 43.5).map((el) => el.textContent.trim()));
  check(small.length === 0, `${tag}: ${selector} at least 44 px high (${small.join(', ')})`);
}

(async () => {
  const browser = await chromium.launch();
  const first = await browser.newContext();
  let name = 'Taller';
  let r = await first.request.post(`${API}/organizations`, { data: {
    organization_name: name, username: 'lucia.m', email: 'lucia.m@example.com', password: PASSWORD,
  } });
  check(r.status() === 201, `found the organization (${r.status()})`);
  const { organization_id: id } = await r.json();
  await first.request.post(`${API}/sessions`, { data: { username: 'lucia.m', password: PASSWORD } });
  const { team_code } = await (await first.request.get(`${API}/organizations/${id}/team-code`)).json();
  for (const username of ['andres.v', 'pedro.r']) {
    r = await first.request.post(`${API}/accounts`, { data: { team_code, username, email: `${username}@example.com`, password: PASSWORD } });
    check(r.status() === 201, `${username} signs up (${r.status()})`);
  }
  r = await first.request.put(`${API}/organizations/${id}/members/andres.v/role`, { data: { role: 'admin' } });
  check(r.ok(), `andres.v is an admin (${r.status()})`);

  for (const [tag, options] of [
    ['computer', { viewport: { width: 1280, height: 800 }, locale: 'es-ES', deviceScaleFactor: 2 }],
    ['phone', { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, locale: 'es-ES', deviceScaleFactor: 2 }],
  ]) {
    const errors = [];
    const contexts = [];
    const signedIn = async (username) => {
      const context = await browser.newContext(options);
      contexts.push(context);
      await context.request.post(`${API}/sessions`, { data: { username, password: PASSWORD } });
      const page = await context.newPage();
      page.on('pageerror', (e) => errors.push(e.message));
      page.on('console', (m) => { if (/Content Security Policy/.test(m.text())) errors.push(m.text()); });
      await page.goto(`${BASE}/organization`);
      check(await titled(page, name), `${tag}: ${username} sees ${name}`);
      return page;
    };
    const lucia = await signedIn('lucia.m');
    const andres = await signedIn('andres.v');
    const pedro = await signedIn('pedro.r');
    check(await seen(pedro.getByText('andres.v')), `${tag}: the member's page is loaded`);
    check(await button(pedro).count() === 0, `${tag}: a member is not offered to rename`);

    // By keyboard.
    check(await seen(button(andres)), `${tag}: an admin is offered to rename`);
    await targets(andres, tag, '.head button');
    await noSideways(andres, `${tag}, the page`);
    await andres.screenshot({ path: `${OUT}/${tag}-rename-organization-page.png` });
    const window = andres.locator('dialog[open]');
    await button(andres).focus();
    await andres.keyboard.press('Enter');
    await field(andres).waitFor();
    check(await field(andres).inputValue() === name, `${tag}: the window has the name of now`);
    check(await field(andres).evaluate((el) => el === document.activeElement), `${tag}: the name has the focus`);
    await targets(andres, tag, 'dialog[open] button, dialog[open] input');
    await noSideways(andres, `${tag}, with the window`);
    await andres.screenshot({ path: `${OUT}/${tag}-rename-organization.png` });
    await andres.keyboard.press('Escape');
    await window.waitFor({ state: 'detached' });
    const focused = await andres.evaluate(() => document.activeElement?.textContent.trim());
    check(focused === 'Cambiar nombre', `${tag}: Escape gives the focus back (${focused})`);

    await andres.keyboard.press('Enter');
    await field(andres).fill('  ');
    await andres.keyboard.press('Enter');
    check(await seen(window.getByText('Escribe el nombre de la organización.')), `${tag}: an empty name is explained`);
    name = `Taller Norte ${tag}`;
    await field(andres).fill(` ${name} `);
    await andres.keyboard.press('Enter');
    check(await titled(andres, name), `${tag}: the title changes at once`);
    check(await working(andres, name), `${tag}: and the menu`);
    check(await seen(andres.getByText(`La organización ahora se llama ${name}.`)), `${tag}: a notice says so`);
    await noSideways(andres, `${tag}, with the notice`);
    await andres.screenshot({ path: `${OUT}/${tag}-rename-organization-done.png` });

    // A member learns it on opening the menu.
    await pedro.locator('.who').click();
    check(await working(pedro, name), `${tag}: a member sees it on opening the menu`);

    // The owner had the old name on screen: theirs stays.
    await button(lucia).click();
    name = `Taller Sur ${tag}`;
    await field(lucia).fill(name);
    await lucia.keyboard.press('Enter');
    check(await titled(lucia, name), `${tag}: the owner's name stays over the admin's`);

    // The admin had the old one too: they are told, and may replace it.
    await button(andres).click();
    const mine = `Taller Este ${tag}`;
    await field(andres).fill(mine);
    await andres.keyboard.press('Enter');
    check(await seen(window.getByText(`Ahora se llama «${name}»`)), `${tag}: the admin is told the name of now`);
    check(await field(andres).inputValue() === mine, `${tag}: what they wrote is still there`);
    await noSideways(andres, `${tag}, told of the change`);
    await andres.screenshot({ path: `${OUT}/${tag}-rename-organization-changed.png` });
    name = mine;
    await andres.keyboard.press('Enter');
    check(await titled(andres, name), `${tag}: saving again replaces it`);

    // As long as it can be, in one word.
    name = `${tag}-${'W'.repeat(80)}`.slice(0, 80);
    await button(lucia).click();
    await field(lucia).fill(name);
    await lucia.keyboard.press('Enter');
    check(await titled(lucia, name), `${tag}: a name of 80 characters`);
    await noSideways(lucia, `${tag}, with a name of 80 characters`);
    await lucia.screenshot({ path: `${OUT}/${tag}-rename-organization-long.png` });

    check(errors.length === 0, `${tag}: no errors on the page (${errors.join('; ')})`);
    for (const context of contexts) await context.close();
  }
  await browser.close();
  console.log(failures.length ? `${failures.length} failed` : 'all passed');
  process.exit(failures.length ? 1 : 0);
})().catch((error) => { console.error(error); process.exit(1); });
