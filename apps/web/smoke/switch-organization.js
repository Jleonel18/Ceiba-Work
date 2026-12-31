// Browser smoke test of switching between organizations (E18-3, D106), on
// the mounted page against the real server, at the width of a computer
// (1280 × 800) and of a phone (390 × 844).
//
// With the keyboard, a member of two organizations switches from the
// person's menu and gets the focus back. A reload keeps the organization of
// its tab and a new tab opens the last one, with nothing in the browser that
// names the person. The address of a project of the other organization opens
// it there, and Back returns to the one before. Someone expelled from the one
// open is told so on opening the menu. On the phone the options are at least
// 44 px high and the page never scrolls sideways.
//
// Needs a server on a new, empty PostgreSQL database, serving the built
// interface, and `psql`: nothing founds a second organization yet (E18-1),
// so it is written in the database.
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
//   CEIBA_SMOKE_DATABASE_URL=postgres://… node apps/web/smoke/switch-organization.js <folder for the screenshots>
//
// It founds the organization itself, so it runs once per database.
//
// Covers: E18-3
const { execFileSync } = require('node:child_process');
const { chromium } = require('playwright');

const BASE = process.env.CEIBA_SMOKE_BASE || 'http://127.0.0.1:8080';
const API = `${BASE}/api/v1`;
const OUT = process.argv[2] || '.';
const DATABASE = process.env.CEIBA_SMOKE_DATABASE_URL;
if (!DATABASE) { console.error('CEIBA_SMOKE_DATABASE_URL is not set'); process.exit(1); }
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };
const PASSWORD = 'Clave-segura-1';
const SOUTH = '0190f000-0000-7000-8000-000000000001';
const SOUTH_CODE = 'BBBB-CCCC-DDDD';

const seen = (locator) => locator.waitFor({ timeout: 20000 }).then(() => true, () => false);
// On a phone its name is in the menu button but not drawn.
const working = (page, name) => page.locator('.who .label', { hasText: name })
  .waitFor({ state: 'attached', timeout: 20000 }).then(() => true, () => false);
const option = (page, name) => page.getByRole('menuitemradio', { name });
const openMenu = async (page) => {
  await page.locator('.who').click();
  await page.locator('.menu.person').waitFor();
};

async function noSideways(page, what) {
  const wide = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
  check(!wide, `${what}: the page does not scroll sideways`);
}

(async () => {
  const browser = await chromium.launch();
  const lucia = await browser.newContext();
  let r = await lucia.request.post(`${API}/organizations`, { data: {
    organization_name: 'Taller Norte', username: 'lucia.m', email: 'lucia.m@example.com', password: PASSWORD,
  } });
  check(r.status() === 201, `found the organization (${r.status()})`);
  const north = (await r.json()).organization_id;
  await lucia.request.post(`${API}/sessions`, { data: { username: 'lucia.m', password: PASSWORD } });
  const { team_code } = await (await lucia.request.get(`${API}/organizations/${north}/team-code`)).json();
  execFileSync('psql', ['-q', '-v', 'ON_ERROR_STOP=1', DATABASE, '-c', `
    INSERT INTO organization (id, name, team_code, revision, created_at, updated_at)
    VALUES ('${SOUTH}', 'Taller Sur', '${SOUTH_CODE}', 1, now(), now());
    INSERT INTO organization_member (organization_id, account_id, role, revision, created_at, updated_at)
    SELECT '${SOUTH}', id, 'owner', 1, now(), now() FROM account WHERE username = 'lucia.m';`]);

  for (const [tag, options] of [
    ['computer', { viewport: { width: 1280, height: 800 }, locale: 'es-ES', deviceScaleFactor: 2 }],
    ['phone', { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, locale: 'es-ES', deviceScaleFactor: 2 }],
  ]) {
    const errors = [];
    const username = `ana.${tag}`;
    const context = await browser.newContext(options);
    const watched = async () => {
      const page = await context.newPage();
      page.on('pageerror', (e) => errors.push(e.message));
      page.on('console', (m) => { if (/Content Security Policy/.test(m.text())) errors.push(m.text()); });
      return page;
    };
    r = await context.request.post(`${API}/accounts`, { data: { team_code, username, email: `${username}@example.com`, password: PASSWORD } });
    check(r.status() === 201, `${tag}: signs up (${r.status()})`);
    await context.request.post(`${API}/sessions`, { data: { username, password: PASSWORD } });

    const page = await watched();
    await page.goto(`${BASE}/projects`);
    check(await working(page, 'Taller Norte'), `${tag}: starts in the only one`);
    await openMenu(page);
    check(await page.getByRole('menuitemradio').count() === 0, `${tag}: with one, no switching is offered`);
    await page.keyboard.press('Escape');

    r = await context.request.post(`${API}/organizations/join`, { data: { team_code: SOUTH_CODE } });
    check(r.status() === 201, `${tag}: joins the other from elsewhere (${r.status()})`);
    const create = async (organization, name, key) => {
      const response = await context.request.post(`${API}/organizations/${organization}/projects`, { data: { name, key, template: 'kanban' } });
      check(response.status() === 201, `${tag}: creates ${key} (${response.status()})`);
      return (await response.json()).project_id;
    };
    const key = tag === 'phone' ? 'MOV' : 'WEB';
    const inNorth = await create(north, 'Sitio del norte', key);
    const inSouth = await create(SOUTH, 'Sitio del sur', key);

    // Opening the menu brings the new one, without reloading.
    await openMenu(page);
    check(await seen(option(page, 'Taller Sur')), `${tag}: the menu learns of the other one`);
    check(await option(page, 'Taller Norte').getAttribute('aria-checked') === 'true', `${tag}: and checks the one open`);
    if (tag === 'phone') {
      const small = await page.$$eval('.menu.person [role^=menuitem]', (all) => all.filter((el) => el.getBoundingClientRect().height < 43.5).length);
      check(small === 0, `${tag}: every option is at least 44 px high`);
    }
    await noSideways(page, `${tag}, with the menu`);
    await page.screenshot({ path: `${OUT}/${tag}-switch-organization.png` });

    // By keyboard: the arrows reach it.
    await page.locator('.menu.person [role^=menuitem]').first().focus();
    for (let i = 0; i < 6 && !(await option(page, 'Taller Sur').evaluate((el) => el === document.activeElement)); i += 1) {
      await page.keyboard.press('ArrowDown');
    }
    await page.keyboard.press('Enter');
    check(await working(page, 'Taller Sur'), `${tag}: Enter switches to it`);
    check(await seen(page.getByText('Sitio del sur').first()), `${tag}: its projects are shown`);
    check(await page.getByText('Sitio del norte').count() === 0, `${tag}: and not those of the other`);
    await page.waitForTimeout(100);
    check(await page.evaluate(() => document.activeElement?.className) === 'who', `${tag}: the focus goes back to the menu button`);

    await page.reload();
    check(await working(page, 'Taller Sur'), `${tag}: a reload stays in it`);
    const second = await watched();
    await second.goto(`${BASE}/projects`);
    check(await working(second, 'Taller Sur'), `${tag}: a new tab opens the last one`);
    await openMenu(second);
    await option(second, 'Taller Norte').click();
    check(await working(second, 'Taller Norte'), `${tag}: the new tab switches`);
    await page.reload();
    check(await working(page, 'Taller Sur'), `${tag}: the first tab keeps its own`);
    const kept = await page.evaluate(() => [localStorage, sessionStorage]
      .flatMap((one) => Object.entries(one)).filter(([name]) => name.includes('last-organization')).flat().join(' '));
    check(kept.length > 0 && !kept.includes(username), `${tag}: what is kept does not name the person`);

    // Addresses do not say the organization.
    await page.goto(`${BASE}/projects/${inNorth}/members`);
    check(await working(page, 'Taller Norte'), `${tag}: the address of a project opens its organization`);
    check(await seen(page.getByText('Sitio del norte').first()), `${tag}: with the project`);
    check(new URL(page.url()).pathname === `/projects/${inNorth}/members`, `${tag}: on the same page of it (${page.url()})`);
    await openMenu(page);
    await option(page, 'Taller Sur').click();
    check(await working(page, 'Taller Sur'), `${tag}: switches from a project`);
    check(new URL(page.url()).pathname === '/projects', `${tag}: to the list of projects`);
    await page.goBack();
    check(await working(page, 'Taller Norte'), `${tag}: Back returns to the project and its organization`);
    await page.goto(`${BASE}/projects/${inSouth}`);
    check(await working(page, 'Taller Sur'), `${tag}: and the other way round`);

    // Expelled from the one open.
    r = await lucia.request.post(`${API}/organizations/${SOUTH}/members/${username}/expulsion`);
    check(r.ok(), `${tag}: is expelled from it (${r.status()})`);
    // The menu goes with the page of the organization lost, maybe before it is
    // seen, so what is waited for is the other one.
    await page.locator('.who').click();
    check(await working(page, 'Taller Norte'), `${tag}: opening the menu leads to the one left`);
    check(await seen(page.getByText(/Ya no perteneces a\s+Taller Sur/)), `${tag}: and says why`);
    await page.keyboard.press('Escape');
    await noSideways(page, `${tag}, with the notice`);
    await page.screenshot({ path: `${OUT}/${tag}-switch-organization-expelled.png` });

    check(errors.length === 0, `${tag}: no errors on the page (${errors.join('; ')})`);
    await context.close();
  }
  await browser.close();
  console.log(failures.length ? `${failures.length} failed` : 'all passed');
  process.exit(failures.length ? 1 : 0);
})().catch((error) => { console.error(error); process.exit(1); });
