// Browser smoke test of the backlog view of a project (E6-4, D57), on the
// mounted page against the real server, at the width of a computer
// (1280 × 800) and of a phone (390 × 844).
//
// It checks what the scenarios of `ceiba-ui` cannot: that the tab «Backlog»
// sits between «Tablero» and «Sprints», that the sections are the active
// sprint, the planned ones and the backlog, with their counts, their rows
// (no epics) and the name of each status; that the mouse drags a row within
// its section and the new order survives a reload, that dropping in the same
// place sends nothing, that Escape puts the row back and that a plain click
// opens the panel; that «Subir» and «Bajar» move a row one place, that the
// button pressed from the keyboard keeps the focus while its row is drawn
// again, and that the ends are `aria-disabled`; that the panel «Épicas»
// (D95) shows the progress of the epic, leaves only its issues, opens it and
// orders next to the rows seen; and on the phone, that it is folded, that the page never scrolls
// sideways, the tabs fit, the buttons are at least 44 × 44 px, a real
// finger (CDP touch input) that holds a row drags it, and a quick swipe
// lifts nothing.
//
// Needs a server on a new, empty database, serving the built interface:
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
//   node apps/web/smoke/backlog.js <folder for the screenshots>
//
// It founds the organization itself, so it runs once per database.
//
// The stories it walks, read by `apps/web/tests/mvp_traceability.rs` (D58):
// Covers: E6-4
const { chromium } = require('playwright');
const { until } = require('./until');

const BASE = process.env.CEIBA_SMOKE_BASE || 'http://127.0.0.1:8080';
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

const section = (page, name) => page.locator('.backlog-section', { has: page.locator(`h2:text-is("${name}")`) });
const keysOf = (page, name) => section(page, name).locator('.backlog-row .key').allInnerTexts();
const row = (page, key) => page.locator(`.backlog-row:has(.backlog-open[aria-label^="${key} "])`);

async function quiet(page) {
  await page.waitForLoadState('networkidle');
  await page.waitForTimeout(300);
}

// Waits until no row waits for the server and nothing is dragged.
async function settled(page) {
  await until(page, () => !document.querySelector('.backlog-row.waiting') && !document.querySelector('.backlog.dragging'));
  await quiet(page);
}

// A mouse drag: press on the row `key`, move past the slop, then to the
// height `aim()` gives once the row's section is in view. It leaves the
// button down when `release` is false.
async function mouseDrag(page, key, aim, { release = true } = {}) {
  await row(page, key).evaluate((el) => el.closest('.backlog-section').scrollIntoView({ block: 'center', behavior: 'instant' }));
  const y = await aim();
  const from = await row(page, key).locator('.backlog-title').boundingBox();
  const x = from.x + 10;
  const start = from.y + from.height / 2;
  await page.mouse.move(x, start);
  await page.mouse.down();
  await page.mouse.move(x, start + 8, { steps: 2 });
  await page.mouse.move(x, y, { steps: 10 });
  if (release) await page.mouse.up();
}

// A real finger on the row `key`, through the browser's own touch input
// (CDP). `hold` is how long it rests first; then it moves to the height `ty`
// (or sideways, for a swipe).
async function touchDrag(page, key, ty, { hold, swipe = false }) {
  const cdp = await page.context().newCDPSession(page);
  const touch = (type, points) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: points });
  const box = await row(page, key).locator('.backlog-open').boundingBox();
  const x = box.x + 20;
  const y = box.y + box.height / 2;
  const tx = swipe ? x : x;
  const to = swipe ? y - 160 : ty;
  const scrollBefore = await page.evaluate(() => window.scrollY);
  await touch('touchStart', [{ x, y, id: 1 }]);
  await page.waitForTimeout(hold);
  for (let i = 1; i <= 8; i += 1) {
    await touch('touchMove', [{ x: tx, y: y + ((to - y) * i) / 8, id: 1 }]);
  }
  const state = await page.evaluate(() => ({
    lifted: document.querySelectorAll('.backlog-row.lifted').length,
    dragging: document.querySelector('.backlog.dragging') !== null,
  }));
  await touch('touchEnd', []);
  await cdp.detach();
  await page.waitForTimeout(400);
  return { ...state, scrolled: (await page.evaluate(() => window.scrollY)) !== scrollBefore };
}

(async () => {
  const browser = await chromium.launch();
  const api = await browser.newContext();
  let r = await api.request.post(`${BASE}/api/v1/organizations`, { data: {
    organization_name: 'Taller Norte', username: 'lucia.m', email: 'lucia@example.com', password: 'Clave-segura-1',
  } });
  check(r.status() === 201, `found the organization (${r.status()})`);
  const org = (await r.json()).organization_id;

  const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, locale: 'es-ES' });
  const call = async (method, path, data) => {
    const response = await context.request.fetch(`${BASE}/api/v1${path}`, { method, data });
    const body = response.headers()['content-type']?.includes('json') ? await response.json() : null;
    return { status: response.status(), body };
  };
  r = await context.request.post(`${BASE}/api/v1/sessions`, { data: { username: 'lucia.m', password: 'Clave-segura-1' } });
  check(r.status() === 201 || r.status() === 200, `sign in (${r.status()})`);
  let a = await call('POST', `/organizations/${org}/projects`, { name: 'Portal de clientes', key: 'PC', template: 'scrum', language: 'es' });
  check(a.status === 201, `create the project (${a.status})`);
  const project = a.body.project_id;
  const base = `/organizations/${org}/projects/${project}`;
  let workflow;
  for (let i = 0; i < 50 && !workflow; i += 1) {
    a = await call('GET', `${base}/workflow`);
    if (a.status === 200) workflow = a.body;
    else await new Promise((done) => setTimeout(done, 200));
  }
  const statusId = (name) => workflow.statuses.find((status) => status.name === name).status_id;

  // PC-1 and PC-2 in the active sprint, PC-3 to PC-5 in the backlog, and an
  // epic (PC-6) that the view does not list.
  const issues = {};
  for (const title of ['Publicar la aplicación', 'Revisar textos', 'Preparar la demo', 'Medir el tiempo de carga', 'Traducir la ayuda']) {
    a = await call('POST', `${base}/issues`, { type: 'task', title });
    check(a.status === 201, `create «${title}» (${a.status})`);
    issues[a.body.key] = a.body;
  }
  a = await call('POST', `${base}/issues`, { type: 'epic', title: 'Lanzamiento' });
  check(a.status === 201, `create the epic (${a.status})`);
  issues[a.body.key] = a.body;
  // PC-3 and PC-5 are of the epic, and nothing of it is done.
  for (const key of ['PC-3', 'PC-5']) {
    a = await call('PUT', `${base}/issues/${issues[key].issue_id}`, { revision: 1, title: issues[key].title, parent_id: issues['PC-6'].issue_id });
    check(a.status === 200, `put ${key} in the epic (${a.status})`);
  }
  const sprints = {};
  for (const name of ['PC Sprint 1', 'PC Sprint 2']) {
    a = await call('POST', `${base}/sprints`, { name, start_date: '2026-12-01', end_date: '2026-12-14' });
    check(a.status === 201, `create «${name}» (${a.status})`);
    sprints[name] = a.body;
  }
  a = await call('POST', `${base}/sprints/${sprints['PC Sprint 1'].sprint_id}/start`, { revision: 1 });
  check(a.status === 200, `start «PC Sprint 1» (${a.status})`);
  for (const key of ['PC-1', 'PC-2']) {
    const issue = issues[key];
    a = await call('PUT', `${base}/issues/${issue.issue_id}`, { revision: 1, title: issue.title, sprint_id: sprints['PC Sprint 1'].sprint_id });
    check(a.status === 200, `plan ${key} in the active sprint (${a.status})`);
  }
  a = await call('PUT', `${base}/issues/${issues['PC-2'].issue_id}/status`, { from: statusId('Por hacer'), to: statusId('En curso') });
  check(a.status === 200, `start PC-2 (${a.status})`);

  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  // Anything the Content-Security-Policy refused (D61).
  page.on('console', (m) => { if (/Content Security Policy/.test(m.text())) errors.push(m.text()); });
  page.on('console', (m) => { if (m.type() === 'warning' && /reactive/i.test(m.text())) errors.push(m.text()); });
  const ranks = [];
  page.on('request', (q) => { if (q.method() === 'PUT' && q.url().endsWith('/rank')) ranks.push(JSON.parse(q.postData() || '{}')); });

  // The tab, between «Tablero» and «Sprints».
  await page.goto(`${BASE}/projects/${project}`);
  await page.waitForSelector('.kcol[data-status]', { timeout: 15000 });
  const tabs = await page.locator('.ptabs a').allInnerTexts();
  check(same(tabs, ['Tablero', 'Backlog', 'Lista', 'Sprints', 'Versiones', 'Cronograma', 'Informes', 'Actividad', 'Miembros']), `the tabs: ${tabs}`);
  await page.getByRole('link', { name: 'Backlog' }).click();
  await page.waitForSelector('.backlog-section', { timeout: 15000 });
  await quiet(page);
  check(page.url().endsWith(`/projects/${project}/backlog`), 'the address is /projects/{id}/backlog');
  check((await page.locator('.ptabs a[aria-current="page"]').innerText()) === 'Backlog', 'the tab is marked as current');

  // The sections.
  const headings = await page.locator('.backlog-section h2').allInnerTexts();
  check(same(headings, ['PC Sprint 1', 'PC Sprint 2', 'Backlog']), `the sections: ${headings}`);
  check((await section(page, 'PC Sprint 1').locator('.sprint-state').innerText()) === 'Sprint activo', 'the active sprint is tagged');
  check((await section(page, 'PC Sprint 2').locator('.sprint-state').innerText()) === 'Planificado', 'the planned sprint is tagged');
  check((await section(page, 'PC Sprint 1').locator('.backlog-count').innerText()) === '2 tareas', 'the active sprint counts 2');
  check((await section(page, 'PC Sprint 2').locator('.backlog-empty').innerText()) === 'No hay tareas.', 'an empty section says so');
  check((await section(page, 'Backlog').locator('.backlog-count').innerText()) === '3 tareas', 'the backlog counts 3, without the epic');
  check(same(await keysOf(page, 'PC Sprint 1'), ['PC-1', 'PC-2']), 'the active sprint lists PC-1 and PC-2');
  check(same(await keysOf(page, 'Backlog'), ['PC-3', 'PC-4', 'PC-5']), 'the backlog lists PC-3 to PC-5');
  check((await row(page, 'PC-2').locator('.backlog-status').innerText()).includes('En curso'), 'a row shows its status');
  check((await row(page, 'PC-1').locator('.itype').innerText()) === 'Tarea', 'a row shows its type');
  check(await page.locator('.backlog-open[aria-label^="PC-6 "]').count() === 0, 'the epic is not listed');
  await page.screenshot({ path: `${OUT}/backlog.png`, fullPage: true });

  // The mouse drags PC-5 above PC-3; the order survives a reload.
  const top = (key, by = 4) => async () => (await row(page, key).boundingBox()).y + by;
  await mouseDrag(page, 'PC-5', top('PC-3'), { release: false });
  check(await page.locator('.backlog-row.lifted').count() === 1, 'the dragged row lifts');
  check(await row(page, 'PC-3').evaluate((el) => el.classList.contains('gap-above')), 'the gap shows above PC-3');
  await page.screenshot({ path: `${OUT}/backlog-dragging.png`, fullPage: true });
  await page.mouse.up();
  check(same(await keysOf(page, 'Backlog'), ['PC-5', 'PC-3', 'PC-4']), 'the row lands at once where it was dropped');
  await settled(page);
  check(ranks.length === 1 && ranks[0].before === issues['PC-3'].issue_id, `one rank sent, before PC-3 (${JSON.stringify(ranks)})`);
  await page.reload();
  await page.waitForSelector('.backlog-row');
  await quiet(page);
  check(same(await keysOf(page, 'Backlog'), ['PC-5', 'PC-3', 'PC-4']), 'the new order survives a reload');
  const board = await call('GET', `${base}/issues`);
  check(board.status === 200, 'the issues read back');

  // Below the last row: after PC-4, never into another section.
  await mouseDrag(page, 'PC-5', async () => {
    const last = await section(page, 'Backlog').boundingBox();
    return last.y + last.height + 20;
  });
  await settled(page);
  check(same(await keysOf(page, 'Backlog'), ['PC-3', 'PC-4', 'PC-5']), 'dropped below the last row, it goes last');
  check(ranks.length === 2 && ranks[1].after === issues['PC-4'].issue_id, `sent after PC-4 (${JSON.stringify(ranks[1])})`);

  // The same place sends nothing.
  await mouseDrag(page, 'PC-4', async () => {
    const box = await row(page, 'PC-4').boundingBox();
    return box.y + box.height / 2;
  });
  await settled(page);
  check(ranks.length === 2 && same(await keysOf(page, 'Backlog'), ['PC-3', 'PC-4', 'PC-5']), 'dropping in the same place sends nothing');

  // Escape puts the row back.
  await mouseDrag(page, 'PC-5', top('PC-3', 2), { release: false });
  check(await page.locator('.backlog-row.lifted').count() === 1, 'a row is lifted before Escape');
  await page.keyboard.press('Escape');
  await page.mouse.up();
  await settled(page);
  check(await page.locator('.backlog-row.lifted').count() === 0 && ranks.length === 2, 'Escape ends the drag and sends nothing');
  check(same(await keysOf(page, 'Backlog'), ['PC-3', 'PC-4', 'PC-5']), 'Escape leaves the order as it was');

  // A plain click opens the panel.
  await row(page, 'PC-4').locator('.backlog-title').click();
  await page.waitForSelector('dialog.issue-panel', { timeout: 5000 });
  check((await page.locator('dialog.issue-panel').innerText()).includes('Medir el tiempo de carga'), 'a click opens the panel of the row');
  await page.keyboard.press('Escape');
  await until(page, () => !document.querySelector('dialog.issue-panel'));

  // «Subir» and «Bajar».
  const up = (key) => row(page, key).getByRole('button', { name: new RegExp(`^Subir ${key} `) });
  const down = (key) => row(page, key).getByRole('button', { name: new RegExp(`^Bajar ${key} `) });
  check((await up('PC-1').getAttribute('aria-disabled')) === 'true', '«Subir» of the first row is aria-disabled');
  check((await down('PC-2').getAttribute('aria-disabled')) === 'true', '«Bajar» of the last row is aria-disabled');
  await down('PC-1').click();
  await settled(page);
  check(same(await keysOf(page, 'PC Sprint 1'), ['PC-2', 'PC-1']), '«Bajar» moves PC-1 one place');
  check(ranks.length === 3 && ranks[2].after === issues['PC-2'].issue_id, `«Bajar» sends after PC-2 (${JSON.stringify(ranks[2])})`);
  await up('PC-1').click();
  await settled(page);
  check(same(await keysOf(page, 'PC Sprint 1'), ['PC-1', 'PC-2']), '«Subir» moves it back');
  check(ranks.length === 4 && ranks[3].before === issues['PC-2'].issue_id, `«Subir» sends before PC-2 (${JSON.stringify(ranks[3])})`);
  check(await page.locator('.backlog-section .notice').count() === 0 && await page.locator('.card-notice').count() === 0, 'no notice after the moves');

  // From the keyboard, the button pressed keeps the focus while its row
  // moves and is drawn again with its new rank, so it can be pressed again.
  const focusedButton = () => page.evaluate(() => {
    const el = document.activeElement;
    return el && el.matches('.backlog-row button') ? el.getAttribute('aria-label') : null;
  });
  await down('PC-1').focus();
  await page.keyboard.press('Enter');
  await settled(page);
  check(same(await keysOf(page, 'PC Sprint 1'), ['PC-2', 'PC-1']), 'Enter on «Bajar» moves PC-1 one place');
  const afterDown = await focusedButton();
  check(/^Bajar PC-1 /.test(afterDown || ''), `«Bajar» of PC-1 keeps the focus (${afterDown})`);
  await page.keyboard.press('Shift+Tab');
  await page.keyboard.press('Enter');
  await settled(page);
  check(same(await keysOf(page, 'PC Sprint 1'), ['PC-1', 'PC-2']), 'Enter on «Subir» moves it back');
  const afterUp = await focusedButton();
  check(/^Subir PC-1 /.test(afterUp || ''), `«Subir» of PC-1 keeps the focus (${afterUp})`);
  check(ranks.length === 6, `one rank per key press (${ranks.length - 4})`);

  // The panel of the epics (D95).
  const epic = page.locator(`.epic[data-epic="${issues['PC-6'].issue_id}"]`);
  const every = page.locator('.epics .filter', { hasText: 'Todas' });
  check((await epic.locator('.epic-progress').innerText()) === '0 de 2 terminadas', 'the epic says how far it is');
  check((await every.getAttribute('aria-pressed')) === 'true', '«Todas» is chosen at first');
  await epic.locator('.filter').click();
  check(same(await keysOf(page, 'Backlog'), ['PC-3', 'PC-5']) && same(await keysOf(page, 'PC Sprint 1'), []), 'the epic leaves only its issues');
  await page.screenshot({ path: `${OUT}/backlog-epic.png`, fullPage: true });
  await mouseDrag(page, 'PC-5', top('PC-3'));
  await settled(page);
  check(ranks.length === 7 && ranks[6].before === issues['PC-3'].issue_id, `ordered next to the row seen (${JSON.stringify(ranks[6])})`);
  await page.locator('.epics .filter', { hasText: 'Sin épica' }).click();
  check(same(await keysOf(page, 'Backlog'), ['PC-4']), '«Sin épica» leaves the ones without');
  await every.click();
  check(same(await keysOf(page, 'Backlog'), ['PC-5', 'PC-3', 'PC-4']), '«Todas» brings them all back, in the new order');
  await epic.locator('.epic-open').click();
  await page.waitForSelector('dialog.issue-panel', { timeout: 5000 });
  check((await page.locator('dialog.issue-panel').innerText()).includes('Lanzamiento'), 'the key opens the epic');
  await page.keyboard.press('Escape');
  await until(page, () => !document.querySelector('dialog.issue-panel'));
  // One of the two gets done: the bar follows.
  a = await call('PUT', `${base}/issues/${issues['PC-3'].issue_id}/status`, { from: statusId('Por hacer'), to: statusId('Hecho') });
  check(a.status === 200, `finish PC-3 (${a.status})`);
  await page.reload();
  await page.waitForSelector('.epic');
  check((await epic.locator('.epic-progress').innerText()) === '1 de 2 terminadas', 'the epic counts the one done');
  const bar = await epic.locator('.epic-bar').evaluate((el) => el.firstElementChild.getBoundingClientRect().width / el.getBoundingClientRect().width);
  check(Math.abs(bar - 0.5) < 0.02, `its bar is half full (${bar})`);
  await page.screenshot({ path: `${OUT}/backlog-epics.png`, fullPage: true });
  // PC-5 goes back to its place, for the phone.
  await down('PC-5').click();
  await settled(page);
  await down('PC-5').click();
  await settled(page);
  check(same(await keysOf(page, 'Backlog'), ['PC-3', 'PC-4', 'PC-5']), 'the order is as before');

  // On a phone.
  const phone = await browser.newContext({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, locale: 'es-ES' });
  await phone.request.post(`${BASE}/api/v1/sessions`, { data: { username: 'lucia.m', password: 'Clave-segura-1' } });
  const small = await phone.newPage();
  small.on('pageerror', (e) => errors.push(e.message));
  // Anything the Content-Security-Policy refused (D61).
  small.on('console', (m) => { if (/Content Security Policy/.test(m.text())) errors.push(m.text()); });
  const phoneRanks = [];
  small.on('request', (q) => { if (q.method() === 'PUT' && q.url().endsWith('/rank')) phoneRanks.push(JSON.parse(q.postData() || '{}')); });
  await small.goto(`${BASE}/projects/${project}/backlog`);
  await small.waitForSelector('.backlog-row', { timeout: 15000 });
  await quiet(small);
  const wide = await small.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
  check(!wide, 'phone: the page does not scroll sideways');
  const lastTab = await small.locator('.ptabs a').last().boundingBox();
  check(lastTab && lastTab.x + lastTab.width <= 390, 'phone: the tabs fit');
  const sizes = await small.$$eval('.backlog-order .btn', (buttons) => buttons.map((b) => { const r = b.getBoundingClientRect(); return [r.width, r.height]; }));
  check(sizes.length > 0 && sizes.every(([w, h]) => w >= 44 && h >= 44), `phone: «Subir» and «Bajar» are at least 44 × 44 px (${JSON.stringify(sizes[0])})`);
  await small.screenshot({ path: `${OUT}/backlog-phone.png`, fullPage: true });
  const toggle = small.locator('.epics-toggle');
  check((await toggle.innerText()).trim() === 'Épicas: Todas' && !(await small.locator('.epics .filters').isVisible()), 'phone: the epics are folded behind the one chosen');
  await toggle.click();
  const epicSizes = await small.$$eval('.epics button', (buttons) => buttons.map((b) => { const r = b.getBoundingClientRect(); return [r.width, r.height]; }));
  check(epicSizes.every(([w, h]) => w >= 44 && h >= 44), `phone: the buttons of the epics are at least 44 × 44 px (${JSON.stringify(epicSizes)})`);
  await small.screenshot({ path: `${OUT}/backlog-phone-epics.png`, fullPage: true });
  await small.locator('.epic .filter').click();
  check((await toggle.innerText()).trim() === 'Épicas: Lanzamiento' && !(await small.locator('.epics .filters').isVisible()), 'phone: choosing one folds them again');
  await toggle.click();
  await small.locator('.epics .filter', { hasText: 'Todas' }).click();

  // A quick swipe lifts nothing.
  let state = await touchDrag(small, 'PC-5', 0, { hold: 30, swipe: true });
  check(state.lifted === 0 && !state.dragging, 'phone: a quick swipe does not lift a row');
  check(phoneRanks.length === 0, 'phone: the swipe moves nothing');
  // Holding PC-5 lifts it; dropped above PC-3 it goes first.
  await small.evaluate(() => window.scrollTo(0, 0));
  await row(small, 'PC-5').scrollIntoViewIfNeeded();
  const above = await row(small, 'PC-3').boundingBox();
  state = await touchDrag(small, 'PC-5', above.y + 4, { hold: 400 });
  check(state.lifted === 1 && state.dragging, 'phone: holding a row lifts it');
  await settled(small);
  check(same(await keysOf(small, 'Backlog'), ['PC-5', 'PC-3', 'PC-4']), 'phone: the finger reorders the backlog');
  check(phoneRanks.length === 1 && phoneRanks[0].before === issues['PC-3'].issue_id, `phone: one rank sent (${JSON.stringify(phoneRanks)})`);
  await small.screenshot({ path: `${OUT}/backlog-phone-after.png`, fullPage: true });

  check(errors.length === 0, `no page errors (${errors.join(' | ')})`);
  await browser.close();
  if (failures.length) {
    console.log(`\n${failures.length} failed`);
    process.exit(1);
  }
  console.log('\nall passed');
})();
