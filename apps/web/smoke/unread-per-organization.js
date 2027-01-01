// Browser smoke test of the unread notifications of each organization (E9-3,
// D110), on the mounted page against the real server, at the width of a
// computer (1280 × 800) and of a phone (390 × 844).
//
// It checks what the scenarios cannot: the number of each organization comes
// from the events stored by the server, the avatar has its dot and tells
// screen readers why, the menu with a long name and a number fits the phone,
// and switching leads to the bell that has them.
//
// Needs a server on a new, empty database, serving the built interface:
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
//   node apps/web/smoke/unread-per-organization.js <folder for the screenshots>
//
// It founds the organizations itself, so it runs once per database.
//
// Covers: E9-3
const { chromium } = require('playwright');

const BASE = process.env.CEIBA_SMOKE_BASE || 'http://127.0.0.1:8080';
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };
const COMPUTER = { viewport: { width: 1280, height: 800 }, locale: 'es-ES', deviceScaleFactor: 2 };
const PHONE = { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, locale: 'en-US', deviceScaleFactor: 2 };
const PASSWORD = 'Clave-segura-1';

async function noSideways(page, what) {
  const wide = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
  check(!wide, `${what}: the page does not scroll sideways`);
}

(async () => {
  const browser = await chromium.launch();
  const errors = [];
  const api = `${BASE}/api/v1`;
  const answered = async (r, status, what) => {
    check(r.status() === status, `${what} (${r.status()})`);
    return status === 204 || !(r.headers()['content-type'] || '').includes('json') ? null : r.json();
  };
  const open = async (options, username) => {
    const context = await browser.newContext(options);
    await answered(await context.request.post(`${api}/sessions`, { data: { username, password: PASSWORD } }), 201, `${username} signs in`);
    const page = await context.newPage();
    page.on('pageerror', (e) => errors.push(e.message));
    page.on('console', (m) => { if (/Content Security Policy/.test(m.text())) errors.push(m.text()); });
    return { page, request: context.request };
  };
  const none = await browser.newContext();
  const founded = await answered(await none.request.post(`${api}/organizations`, { data: {
    organization_name: 'Taller Norte', username: 'lucia.m', email: 'lucia@example.com', password: PASSWORD,
  } }), 201, 'found the organization');
  const org = `${api}/organizations/${founded.organization_id}`;
  const lucia = await open(COMPUTER, 'lucia.m');
  const code = await answered(await lucia.request.get(`${org}/team-code`), 200, 'read the team code');
  await answered(await none.request.post(`${api}/accounts`, { data: {
    team_code: code.team_code, username: 'mateo.r', email: 'mateo@example.com', password: PASSWORD,
  } }), 201, 'mateo.r signs up');
  await answered(await lucia.request.put(`${org}/plugins`, { data: { use: 'team', chosen: ['notifications'], revision: 0 } }), 200, 'Taller Norte uses the notifications');
  const { project_id: project } = await answered(await lucia.request.post(`${org}/projects`, { data: {
    name: 'Portal de clientes', key: 'PC', template: 'scrum', language: 'es',
  } }), 201, 'create the project');
  const { members } = await answered(await lucia.request.get(`${org}/members`), 200, 'read the members');
  const mateoId = members.find((m) => m.username === 'mateo.r').account_id;
  await answered(await lucia.request.post(`${org}/projects/${project}/members`, { data: { account_id: mateoId, role: 'member' } }), 201, 'add mateo.r to it');
  for (let i = 0; i < 50; i += 1) {
    if ((await lucia.request.get(`${org}/projects/${project}/workflow`)).status() === 200) break;
    await lucia.page.waitForTimeout(100);
  }
  // First by name, so it is the one that opens; it does not use the plugin.
  const LONG = 'Almacén central de repuestos y herramientas del litoral';
  const mateo = await open(COMPUTER, 'mateo.r');
  await answered(await mateo.request.post(`${api}/account/organizations`, { data: { organization_name: LONG } }), 201, 'mateo.r founds his own');

  const dot = (page) => page.locator('.who .elsewhere');
  const who = (page) => page.locator('.who');
  const option = (page, name) => page.locator('.menu.person .orgs [role=menuitemradio]', { hasText: name });
  await mateo.page.goto(`${BASE}/projects`);
  await who(mateo.page).waitFor();
  await mateo.page.waitForTimeout(500);
  check(await dot(mateo.page).count() === 0, 'nothing unread: no dot');
  await who(mateo.page).click();
  await option(mateo.page, 'Taller Norte').waitFor();
  check(await mateo.page.locator('.orgs .unread').count() === 0, 'and no number in the menu');
  await mateo.page.keyboard.press('Escape');

  const issues = `${org}/projects/${project}/issues`;
  const mention = async (times) => {
    for (let i = 0; i < times; i += 1) {
      const r = await lucia.request.post(issues, { data: { type: 'task', title: `Revisar la entrega ${i}`, description: '@mateo.r ¿la ves?' } });
      check(r.status() === 201, `mention mateo.r (${r.status()})`);
    }
  };
  const counted = async () => (await (await mateo.request.get(`${api}/account/notifications`)).json()).organizations;
  const arrive = async (total) => {
    for (let i = 0; i < 80 && (await counted())[0]?.unread !== total; i += 1) await mateo.page.waitForTimeout(100);
    const now = await counted();
    check(now.length === 1 && now[0].id === founded.organization_id && now[0].unread === total, `the server counts ${total} in Taller Norte alone (${JSON.stringify(now)})`);
  };
  await mention(2);
  await arrive(2);

  // Opening the menu asks again, without waiting for the minute.
  await who(mateo.page).click();
  await option(mateo.page, 'Taller Norte').locator('.unread').waitFor({ timeout: 10000 });
  check(/^2\s*sin leer$/.test((await option(mateo.page, 'Taller Norte').locator('.unread').textContent()).trim()), 'the menu tells two unread in Taller Norte');
  check(await option(mateo.page, 'Almacén').locator('.unread').count() === 0, 'and none in the one without the plugin');
  check(await dot(mateo.page).count() === 1, 'the avatar has its dot');
  check(/avisos sin leer en otra organización/.test(await who(mateo.page).getAttribute('aria-label')), 'and its button says why');
  check(await mateo.page.locator('button.bell').count() === 0, 'even though the one open has no bell');
  await mateo.page.waitForTimeout(300);
  await mateo.page.screenshot({ path: `${OUT}/unread-menu-computer.png` });
  await mateo.page.keyboard.press('Escape');

  // On a phone, in English, with a number of two digits.
  await mention(10);
  await arrive(12);
  const phone = await open(PHONE, 'mateo.r');
  await phone.page.goto(`${BASE}/projects`);
  await dot(phone.page).waitFor({ timeout: 10000 });
  await noSideways(phone.page, 'the bar on a phone');
  await phone.page.screenshot({ path: `${OUT}/unread-dot-phone.png` });
  await who(phone.page).tap();
  await option(phone.page, 'Taller Norte').locator('.unread').waitFor();
  await phone.page.waitForTimeout(300);
  await noSideways(phone.page, 'the menu on a phone');
  check(/^12\s*unread$/.test((await option(phone.page, 'Taller Norte').locator('.unread').textContent()).trim()), 'the exact number is told, also above nine');
  const row = await option(phone.page, 'Taller Norte').boundingBox();
  check(row.height >= 44 && row.x >= 0 && row.x + row.width <= 390, `its row fits the phone (${Math.round(row.width)} × ${Math.round(row.height)})`);
  const long = option(phone.page, 'Almacén');
  check(await long.evaluate((b) => b.scrollWidth <= b.clientWidth), 'the long name is cut inside its row');
  await phone.page.screenshot({ path: `${OUT}/unread-menu-phone.png` });

  // Switching: they are in its bell now, and elsewhere there is nothing.
  await option(phone.page, 'Taller Norte').tap();
  await phone.page.locator('.bell .count').waitFor({ timeout: 10000 });
  await dot(phone.page).waitFor({ state: 'detached', timeout: 10000 });
  check(true, 'in Taller Norte the bell has them and the dot goes');
  await phone.page.locator('button.bell').tap();
  await phone.page.getByRole('menuitem', { name: 'Mark all as read' }).tap();
  await phone.page.locator('.bell .count').waitFor({ state: 'detached' });
  await phone.page.keyboard.press('Escape');
  await arrive(0);
  await who(phone.page).tap();
  await option(phone.page, 'Almacén').tap();
  await phone.page.locator('button.bell').waitFor({ state: 'detached', timeout: 10000 });
  await phone.page.waitForTimeout(500);
  check(await dot(phone.page).count() === 0, 'once read, going back shows no dot');

  check(errors.length === 0, `no page errors (${errors.join('; ')})`);
  await browser.close();
  console.log(failures.length ? `\n${failures.length} FAILED` : '\nall ok');
  process.exit(failures.length ? 1 : 0);
})().catch((e) => { console.error(e); process.exit(1); });
