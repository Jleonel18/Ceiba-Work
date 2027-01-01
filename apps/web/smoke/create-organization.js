// Browser smoke test of founding one's own organization (E18-1, D107), on
// the mounted page against the real server, at the width of a computer
// (1280 × 800) and of a phone (390 × 844).
//
// From the person's menu, by keyboard, a member opens the window: it warns
// about the password, the account and the deletion, Escape gives the focus
// back and an empty name is explained. The new organization opens with a
// notice that leads to its team code, and someone else joins with it. At the
// limit of the server the window says so. Someone expelled from their only
// organization founds theirs from the screen that says so. On the phone the
// controls are at least 44 px high and the page never scrolls sideways.
//
// Needs a server on a new, empty PostgreSQL database, serving the built
// interface:
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
//   node apps/web/smoke/create-organization.js <folder for the screenshots>
//
// It founds the first organization itself, so it runs once per database.
//
// Covers: E18-1
const { chromium } = require('playwright');

const BASE = process.env.CEIBA_SMOKE_BASE || 'http://127.0.0.1:8080';
const API = `${BASE}/api/v1`;
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };
const PASSWORD = 'Clave-segura-1';

const seen = (locator) => locator.first().waitFor({ timeout: 20000 }).then(() => true, () => false);
// On a phone its name is in the menu button but not drawn.
const working = (page, name) => page.locator('.who .label', { hasText: name })
  .waitFor({ state: 'attached', timeout: 20000 }).then(() => true, () => false);
const nameOf = (page) => page.locator('dialog[open] #org-name');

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
  const lucia = await browser.newContext();
  let r = await lucia.request.post(`${API}/organizations`, { data: {
    organization_name: 'Taller Norte', username: 'lucia.m', email: 'lucia.m@example.com', password: PASSWORD,
  } });
  check(r.status() === 201, `found the first organization (${r.status()})`);
  const north = (await r.json()).organization_id;
  await lucia.request.post(`${API}/sessions`, { data: { username: 'lucia.m', password: PASSWORD } });
  const { team_code } = await (await lucia.request.get(`${API}/organizations/${north}/team-code`)).json();

  for (const [tag, options] of [
    ['computer', { viewport: { width: 1280, height: 800 }, locale: 'es-ES', deviceScaleFactor: 2 }],
    ['phone', { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, locale: 'es-ES', deviceScaleFactor: 2 }],
  ]) {
    const errors = [];
    const contexts = [];
    const signedUp = async (username) => {
      const context = await browser.newContext(options);
      contexts.push(context);
      const response = await context.request.post(`${API}/accounts`, { data: { team_code, username, email: `${username}@example.com`, password: PASSWORD } });
      check(response.status() === 201, `${tag}: ${username} signs up (${response.status()})`);
      await context.request.post(`${API}/sessions`, { data: { username, password: PASSWORD } });
      const page = await context.newPage();
      page.on('pageerror', (e) => errors.push(e.message));
      page.on('console', (m) => { if (/Content Security Policy/.test(m.text())) errors.push(m.text()); });
      return page;
    };

    const ana = await signedUp(`ana.${tag}`);
    await ana.goto(`${BASE}/account`);
    const openWindow = async () => {
      await ana.locator('.who').focus();
      await ana.keyboard.press('Enter');
      const option = ana.getByRole('menuitem', { name: 'Crear una organización' });
      await option.waitFor();
      await targets(ana, tag, '.menu.person [role^=menuitem]');
      await noSideways(ana, `${tag}, with the menu`);
      await ana.screenshot({ path: `${OUT}/${tag}-create-organization-menu.png` });
      await option.focus();
      await ana.keyboard.press('Enter');
      await nameOf(ana).waitFor();
    };
    await openWindow();
    const window = ana.locator('dialog[open]');
    for (const warning of ['ningún admin podrá darte un código', 'No podrás desactivar tu cuenta', 'no se puede eliminar']) {
      check(await seen(window.getByText(warning)), `${tag}: the window warns: ${warning}`);
    }
    check(await nameOf(ana).evaluate((el) => el === document.activeElement), `${tag}: the name has the focus`);
    await targets(ana, tag, 'dialog[open] button, dialog[open] input');
    await noSideways(ana, `${tag}, with the window`);
    await ana.screenshot({ path: `${OUT}/${tag}-create-organization.png` });
    await ana.keyboard.press('Escape');
    await window.waitFor({ state: 'detached' });
    const focused = await ana.evaluate(() => document.activeElement?.className);
    check(focused === 'who', `${tag}: Escape gives the focus back (${focused})`);

    await openWindow();
    await ana.keyboard.press('Enter');
    check(await seen(window.getByText('Escribe el nombre de la organización.')), `${tag}: an empty name is explained`);
    const south = `Taller Sur ${tag}`;
    await nameOf(ana).fill(south);
    await ana.keyboard.press('Enter');
    check(await working(ana, south), `${tag}: the new organization opens`);
    check(new URL(ana.url()).pathname === '/projects', `${tag}: on its projects (${ana.url()})`);
    check(await seen(ana.getByText(`Ya eres owner de ${south}`)), `${tag}: a notice says it is theirs`);
    await targets(ana, tag, '.notice-acts a');
    await noSideways(ana, `${tag}, with the notice`);
    await ana.screenshot({ path: `${OUT}/${tag}-create-organization-done.png` });
    await ana.getByRole('link', { name: 'Ver el código' }).click();
    await ana.waitForURL(`${BASE}/organization`);
    check(await ana.getByText('Ya eres owner de').count() === 0, `${tag}: it goes away on another page`);

    const mine = async (page) => (await (await page.request.get(`${API}/me`)).json()).organizations;
    const { id } = (await mine(ana)).find((one) => one.name === south);
    const code = (await (await ana.request.get(`${API}/organizations/${id}/team-code`)).json()).team_code;
    check(await seen(ana.getByText(code)), `${tag}: its team code is there`);
    const leo = await signedUp(`leo.${tag}`);
    r = await leo.request.post(`${API}/organizations/join`, { data: { team_code: code } });
    check(r.status() === 201, `${tag}: someone else joins with it (${r.status()})`);

    // Up to the limit of the server.
    for (let owned = 1; owned < 5; owned += 1) {
      r = await ana.request.post(`${API}/account/organizations`, { data: { organization_name: `Otra ${owned}` } });
      check(r.status() === 201, `${tag}: founds number ${owned + 1} (${r.status()})`);
    }
    await openWindow();
    await nameOf(ana).fill('Una más');
    await ana.keyboard.press('Enter');
    check(await seen(window.getByText('Ya tienes todas las organizaciones')), `${tag}: the limit is explained`);
    await noSideways(ana, `${tag}, at the limit`);
    await ana.screenshot({ path: `${OUT}/${tag}-create-organization-limit.png` });

    // Expelled from the only one.
    const eva = await signedUp(`eva.${tag}`);
    r = await lucia.request.post(`${API}/organizations/${north}/members/eva.${tag}/expulsion`);
    check(r.ok(), `${tag}: eva is expelled (${r.status()})`);
    await eva.goto(`${BASE}/projects`);
    const create = eva.getByRole('button', { name: 'Crear una organización' });
    check(await seen(create), `${tag}: whoever was expelled is offered to found one`);
    await targets(eva, tag, '.out section button');
    await noSideways(eva, `${tag}, in the screen of the expelled`);
    await eva.screenshot({ path: `${OUT}/${tag}-create-organization-expelled.png` });
    await create.click();
    await nameOf(eva).fill(`Taller de Eva ${tag}`);
    await eva.keyboard.press('Enter');
    check(await working(eva, `Taller de Eva ${tag}`), `${tag}: and works in theirs`);
    check(await seen(eva.getByText('Ya eres owner de')), `${tag}: told that it is theirs`);

    check(errors.length === 0, `${tag}: no errors on the page (${errors.join('; ')})`);
    for (const context of contexts) await context.close();
  }
  await browser.close();
  console.log(failures.length ? `${failures.length} failed` : 'all passed');
  process.exit(failures.length ? 1 : 0);
})().catch((error) => { console.error(error); process.exit(1); });
