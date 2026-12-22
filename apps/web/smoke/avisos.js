// Browser smoke test of the notifications plugin (E9-1, E9-2, D72), on the
// mounted page against the real server, at the width of a computer
// (1280 × 800) and of a phone (390 × 844).
//
// It checks what the scenarios cannot: the notification travels from the
// event stored by the server to the bell of the other person, the menu of
// the bell opens, closes and takes the keyboard, pressing a notification
// opens its issue, the bell comes with its plugin and goes without it, and
// nothing scrolls sideways on a phone.
//
// Needs a server on a new, empty database, serving the built interface:
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
//   node apps/web/smoke/avisos.js <folder for the screenshots>
//
// It founds the organization itself, so it runs once per database.
//
// Covers: E9-1, E9-2
const { chromium } = require('playwright');
const { until } = require('./until');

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
  const { project_id: project } = await answered(await lucia.request.post(`${org}/projects`, { data: {
    name: 'Portal de clientes', key: 'PC', template: 'scrum', language: 'es',
  } }), 201, 'create the project');
  const { members } = await answered(await lucia.request.get(`${org}/members`), 200, 'read the members');
  const mateoId = members.find((m) => m.username === 'mateo.r').account_id;
  await answered(await lucia.request.post(`${org}/projects/${project}/members`, { data: { account_id: mateoId, role: 'member' } }), 201, 'add mateo.r to it');
  // The columns are prepared right after the project (D37).
  let workflow;
  for (let i = 0; i < 50 && !workflow; i += 1) {
    const r = await lucia.request.get(`${org}/projects/${project}/workflow`);
    if (r.status() === 200) workflow = await r.json();
    else await lucia.page.waitForTimeout(100);
  }

  // The owner turns the plugin on, on its page (E11-4).
  const bell = (page) => page.locator('button.bell');
  const count = (page) => page.locator('.bell .count');
  const items = (page) => page.locator('.bell-menu .notice-item');
  await lucia.page.goto(`${BASE}/plugins`);
  await lucia.page.waitForSelector('.plugins-page');
  check(await bell(lucia.page).count() === 0, 'no bell before the plugin is chosen');
  await answered(await lucia.request.put(`${org}/plugins`, { data: { use: 'team', chosen: [], revision: 0 } }), 200, 'the use is known');
  await lucia.page.reload();
  const plugin = lucia.page.locator('.plugin', { hasText: 'Avisos' }).first();
  await plugin.waitFor();
  await lucia.page.waitForTimeout(400);
  await lucia.page.screenshot({ path: `${OUT}/avisos-plugins.png` });
  await plugin.click();
  await lucia.page.getByRole('button', { name: 'Guardar', exact: true }).click();
  await bell(lucia.page).waitFor({ timeout: 10000 });
  check(true, 'the bell appears once the plugin is saved');
  await bell(lucia.page).click();
  check(await lucia.page.locator('.bell-menu .help').count() === 1, 'an empty bell says what it is for');
  await lucia.page.waitForTimeout(300);
  await lucia.page.screenshot({ path: `${OUT}/avisos-vacia.png` });
  await lucia.page.keyboard.press('Escape');
  check(await lucia.page.locator('.bell-menu').count() === 0, 'Escape closes the bell');

  // Lucía mentions Mateo twice; Mateo is told.
  const mateo = await open(COMPUTER, 'mateo.r');
  const issues = `${org}/projects/${project}/issues`;
  const create = async (data) => {
    const r = await lucia.request.post(issues, { data: { type: 'task', ...data } });
    const body = await r.json();
    check(r.status() === 201, `create «${data.title}» (${r.status()} ${r.status() === 201 ? '' : JSON.stringify(body)})`);
    return body.issue_id || body.id;
  };
  const first = await create({ title: 'Publicar la aplicación en la tienda antes de que termine el trimestre' });
  const second = await create({ title: 'Corregir el pie de página', description: 'Hola @Mateo.R, ¿la ves?' });
  await answered(await lucia.request.post(`${issues}/${first}/comments`, { data: { body: '@mateo.r ¿la revisas?' } }), 201, 'comment with a mention');

  const told = async () => (await (await mateo.request.get(`${org}/notifications`)).json());
  for (let i = 0; i < 50 && (await told()).unread < 2; i += 1) await mateo.page.waitForTimeout(100);
  await mateo.page.goto(`${BASE}/projects`);
  await until(mateo.page, () => document.querySelector('.bell .count')?.textContent === '2', null, { timeout: 10000, what: 'two unread' });
  check(true, 'the other person sees two unread');
  await bell(mateo.page).click();
  await items(mateo.page).first().waitFor();
  await mateo.page.waitForTimeout(300);
  check(/lucia\.m te mencionó/.test(await items(mateo.page).first().innerText()), 'the newest says who did what');
  await mateo.page.screenshot({ path: `${OUT}/avisos-computadora.png` });
  await bell(mateo.page).evaluate((b) => b.blur());
  await mateo.page.locator('.who').click();
  check(await mateo.page.locator('.bell-menu').count() === 0, 'opening the menu of the person closes the bell');
  await mateo.page.keyboard.press('Escape');

  await bell(mateo.page).click();
  await items(mateo.page).first().click();
  await mateo.page.locator('dialog[open]').waitFor({ timeout: 10000 });
  check(/Publicar la aplicación/.test(await mateo.page.locator('dialog[open]').innerText()), 'pressing it opens its issue');
  check(mateo.page.url().endsWith(`/projects/${project}`), `at the address of its board (${mateo.page.url()})`);
  await mateo.page.waitForTimeout(400);
  check(await count(mateo.page).innerText() === '1', 'and leaves one unread');
  await mateo.page.screenshot({ path: `${OUT}/avisos-tarea.png` });
  await mateo.page.keyboard.press('Escape');
  await mateo.page.locator('dialog[open]').waitFor({ state: 'detached' });

  // The same project, already on its board, for the other one.
  await bell(mateo.page).click();
  await items(mateo.page).last().click();
  await mateo.page.locator('dialog[open]').waitFor({ timeout: 10000 });
  check(/Corregir el pie/.test(await mateo.page.locator('dialog[open]').innerText()), 'on the board already open too');
  await mateo.page.waitForTimeout(400);
  check(await count(mateo.page).count() === 0, 'and none is left unread');

  // On a phone, in English.
  await answered(await lucia.request.post(`${issues}/${second}/comments`, { data: { body: 'Gracias @mateo.r' } }), 201, 'another mention');
  for (let i = 0; i < 50 && (await told()).unread < 1; i += 1) await mateo.page.waitForTimeout(100);
  const phone = await open(PHONE, 'mateo.r');
  await phone.page.goto(`${BASE}/projects`);
  await count(phone.page).waitFor({ timeout: 10000 });
  await noSideways(phone.page, 'the bar on a phone');
  await phone.page.screenshot({ path: `${OUT}/avisos-telefono-barra.png` });
  await bell(phone.page).tap();
  await items(phone.page).first().waitFor();
  await phone.page.waitForTimeout(300);
  await noSideways(phone.page, 'the bell on a phone');
  const box = await phone.page.locator('.bell-menu').boundingBox();
  check(box.x >= 0 && box.x + box.width <= 390, 'the bell fits the phone');
  await phone.page.screenshot({ path: `${OUT}/avisos-telefono.png` });
  await phone.page.getByRole('menuitem', { name: 'Mark all as read' }).tap();
  await count(phone.page).waitFor({ state: 'detached' });
  for (let i = 0; i < 30 && (await told()).unread > 0; i += 1) await phone.page.waitForTimeout(100);
  check((await told()).unread === 0, 'mark all as read reaches the server');
  // The owner has three tabs besides the bell.
  const owner = await open(PHONE, 'lucia.m');
  await owner.page.goto(`${BASE}/projects`);
  await bell(owner.page).waitFor();
  await noSideways(owner.page, 'the bar of the owner on a phone');
  const tabs = await owner.page.locator('.tabs').evaluate((t) => t.scrollWidth - t.clientWidth);
  check(tabs <= 0, `the three tabs of the owner fit beside the bell (${tabs} px over)`);
  await owner.page.screenshot({ path: `${OUT}/avisos-telefono-owner.png` });

  // Without the plugin the bell goes.
  await plugin.click();
  await lucia.page.getByRole('button', { name: 'Guardar', exact: true }).click();
  await bell(lucia.page).waitFor({ state: 'detached', timeout: 10000 });
  check(true, 'the bell goes with its plugin');

  check(errors.length === 0, `no page errors (${errors.join('; ')})`);
  await browser.close();
  console.log(failures.length ? `\n${failures.length} FAILED` : '\nall ok');
  process.exit(failures.length ? 1 : 0);
})().catch((e) => { console.error(e); process.exit(1); });
