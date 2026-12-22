// Browser smoke test of the sprints of the issues (E6-2, D55) and of
// closing a sprint (E6-3, D56), on the mounted page against the real server.
//
// It checks what the scenarios of `ceiba-ui` cannot: that the board shows
// only the active sprint until «Todas» is chosen, that the edit form plans
// an issue in a sprint (E4-2, D55), that «Cerrar» closes the active sprint, and that the
// server's delivery hands `SprintClosed` to the reaction of issues, which
// moves the unfinished issues while the finished ones stay, out of the board
// (D58). On a phone
// (390 × 844) the page never scrolls sideways and the dialog fits.
//
// Needs a server on a new, empty database, serving the built interface:
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
//   node apps/web/smoke/sprints.js <folder for the screenshots>
//
// It founds the organization itself, so it runs once per database.
//
// The stories it walks, read by `apps/web/tests/mvp_traceability.rs` (D58):
// Covers: E4-2, E6-2, E6-3
const { chromium } = require('playwright');

const BASE = 'http://127.0.0.1:8080';
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };

const column = (page, name) => page.locator(`.kcol[aria-label^="${name}"]`);
const keysOf = (page, name) => column(page, name).locator('.card .key').allInnerTexts();
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

async function quiet(page) {
  await page.waitForLoadState('networkidle');
  await page.waitForTimeout(300);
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
  // The workflow is prepared in reaction to the creation of the project.
  let workflow;
  for (let i = 0; i < 50 && !workflow; i += 1) {
    a = await call('GET', `${base}/workflow`);
    if (a.status === 200) workflow = a.body;
    else await new Promise((done) => setTimeout(done, 200));
  }
  const statusId = (name) => workflow.statuses.find((status) => status.name === name).status_id;

  const issues = {};
  for (const title of ['Publicar la aplicación', 'Revisar textos', 'Preparar la demo']) {
    a = await call('POST', `${base}/issues`, { type: 'task', title });
    check(a.status === 201, `create «${title}» (${a.status})`);
    issues[a.body.key] = a.body;
  }
  const sprints = {};
  for (const [name, start, end] of [['PC Sprint 1', '2026-12-01', '2026-12-14'], ['PC Sprint 2', '2026-12-15', '2026-12-28']]) {
    a = await call('POST', `${base}/sprints`, { name, start_date: start, end_date: end });
    check(a.status === 201, `create «${name}» (${a.status})`);
    sprints[name] = a.body;
  }
  a = await call('POST', `${base}/sprints/${sprints['PC Sprint 1'].sprint_id}/start`, { revision: 1 });
  check(a.status === 200, `start «PC Sprint 1» (${a.status})`);
  // PC-2 in the sprint and finished, through the API.
  const pc2 = issues['PC-2'];
  a = await call('PUT', `${base}/issues/${pc2.issue_id}`, { revision: 1, title: pc2.title, sprint_id: sprints['PC Sprint 1'].sprint_id });
  check(a.status === 200 && a.body.sprint_id === sprints['PC Sprint 1'].sprint_id, `plan PC-2 through the API (${a.status})`);
  a = await call('PUT', `${base}/issues/${pc2.issue_id}/status`, { from: statusId('Por hacer'), to: statusId('Hecho') });
  check(a.status === 200, `finish PC-2 (${a.status})`);

  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  // Anything the Content-Security-Policy refused (D61).
  page.on('console', (m) => { if (/Content Security Policy/.test(m.text())) errors.push(m.text()); });
  await page.goto(`${BASE}/projects/${project}`);
  await page.waitForSelector('.kcol[data-status]', { timeout: 15000 });
  await quiet(page);

  // The active sprint: only its issues, and the choice of «Todas».
  const scope = page.locator('.board-scope');
  check(await scope.count() === 1, 'the board offers «Sprint activo» and «Todas»');
  check((await scope.locator('button').first().innerText()).includes('PC Sprint 1'), 'the active sprint is named');
  check(same(await keysOf(page, 'Por hacer'), []), 'the active sprint has nothing to do yet');
  check(same(await keysOf(page, 'Hecho'), ['PC-2']), 'the finished issue of the sprint is shown');
  await scope.getByRole('button', { name: 'Todas' }).click();
  check(same(await keysOf(page, 'Por hacer'), ['PC-1', 'PC-3']), '«Todas» shows the backlog too');
  await page.screenshot({ path: `${OUT}/sprints-board-all.png`, fullPage: true });

  // Planning PC-1 in the active sprint from its panel.
  await page.locator('.card[aria-label^="PC-1 "]').click();
  await page.getByRole('button', { name: 'Editar', exact: true }).click();
  const select = page.locator('#edit-sprint');
  check(await select.count() === 1, 'the edit form offers the sprint');
  const options = await select.locator('option').allInnerTexts();
  check(same(options, ['Backlog', 'PC Sprint 1', 'PC Sprint 2']), `the sprints offered: ${options}`);
  await select.selectOption({ label: 'PC Sprint 1' });
  await page.screenshot({ path: `${OUT}/sprints-edit.png`, fullPage: true });
  await page.getByRole('button', { name: 'Guardar' }).click();
  await quiet(page);
  check((await page.locator('.issue-panel .facts').innerText()).includes('PC Sprint 1'), 'the panel shows the sprint');
  await page.keyboard.press('Escape');
  await scope.getByRole('button', { name: /Sprint activo/ }).click();
  check(same(await keysOf(page, 'Por hacer'), ['PC-1']), 'the active sprint now has PC-1');
  check((await page.locator('.card[aria-label^="PC-1 "] .card-sprint').innerText()) === 'PC Sprint 1', 'the card names its sprint');
  await page.screenshot({ path: `${OUT}/sprints-board-active.png`, fullPage: true });

  // Closing the sprint: the unfinished PC-1 goes to «PC Sprint 2».
  await page.getByRole('link', { name: 'Sprints' }).click();
  await page.waitForSelector('.sprint-card');

  // Typing key by key, as a person does: the field keeps the focus and
  // every letter (D67).
  await page.getByRole('button', { name: 'Crear sprint' }).click();
  for (const [field, text] of [['#sprint-name', 'Sprint de prueba'], ['#sprint-goal', 'Que nadie pierda letras']]) {
    await page.locator(field).click();
    await page.keyboard.press('Control+A'); // The name comes filled in.
    await page.keyboard.type(text);
    check((await page.locator(field).inputValue()) === text, `${field} keeps what is typed`);
    check(await page.locator(field).evaluate((e) => e === document.activeElement), `${field} keeps the focus`);
  }
  await page.locator('#sprint-start').fill('2027-01-04');
  await page.locator('#sprint-end').fill('2027-01-17');
  check((await page.locator('#sprint-goal').inputValue()) === 'Que nadie pierda letras', 'the dates leave the goal as it was');
  await page.keyboard.press('Escape');

  const active = page.locator('.sprint-card', { hasText: 'PC Sprint 1' });
  await active.getByRole('button', { name: 'Cerrar' }).click();
  const dialog = page.getByRole('dialog');
  check((await dialog.innerText()).includes('Las tareas terminadas se quedan en este sprint.'), 'the confirmation says what stays');
  await dialog.locator('#sprint-close-to').selectOption({ label: 'PC Sprint 2' });
  await page.waitForTimeout(200);
  check((await dialog.locator('#sprint-close-to option:checked').innerText()) === 'PC Sprint 2', 'the chosen destination stays chosen');
  await page.screenshot({ path: `${OUT}/sprints-close.png`, fullPage: true });
  await dialog.getByRole('button', { name: 'Cerrar sprint' }).click();
  await quiet(page);
  check(await page.locator('.sprint-card', { hasText: 'PC Sprint 1' }).count() === 0, 'the closed sprint leaves the list');

  // The reaction of issues, through the delivery of the server.
  let moved;
  for (let i = 0; i < 30; i += 1) {
    a = await call('GET', `${base}/issues`);
    moved = a.body.issues;
    if (moved.find((issue) => issue.key === 'PC-1').sprint_id === sprints['PC Sprint 2'].sprint_id) break;
    await new Promise((done) => setTimeout(done, 200));
  }
  const sprintOf = (key) => moved.find((issue) => issue.key === key).sprint_id;
  check(sprintOf('PC-1') === sprints['PC Sprint 2'].sprint_id, 'the unfinished PC-1 went to «PC Sprint 2»');
  check(sprintOf('PC-2') === sprints['PC Sprint 1'].sprint_id, 'the finished PC-2 stayed in the closed sprint');
  check(sprintOf('PC-3') === null, 'PC-3 stayed in the backlog');
  // No issue goes to the closed sprint any more.
  const pc3 = moved.find((issue) => issue.key === 'PC-3');
  a = await call('PUT', `${base}/issues/${pc3.issue_id}`, { revision: pc3.revision, title: pc3.title, sprint_id: sprints['PC Sprint 1'].sprint_id });
  check(a.status === 409 && a.body.code === 'sprint_closed', `the closed sprint takes no issue (${a.status} ${a.body && a.body.code})`);

  await page.getByRole('link', { name: 'Tablero' }).click();
  await page.waitForSelector('.kcol[data-status]');
  await quiet(page);
  check(await page.locator('.board-scope').count() === 0, 'without an active sprint there is nothing to choose');
  check((await page.locator('.card[aria-label^="PC-1 "] .card-sprint').innerText()) === 'PC Sprint 2', 'PC-1 says «PC Sprint 2»');
  // The finished PC-2 stays in the closed sprint, which the board no longer
  // shows (D58).
  check(await page.locator('.card[aria-label^="PC-2 "]').count() === 0, 'the board leaves out PC-2, in the closed sprint');
  await page.screenshot({ path: `${OUT}/sprints-board-after.png`, fullPage: true });

  // On a phone: no sideways scroll of the page, and the dialog fits.
  const phone = await browser.newContext({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, locale: 'es-ES' });
  await phone.request.post(`${BASE}/api/v1/sessions`, { data: { username: 'lucia.m', password: 'Clave-segura-1' } });
  a = await call('POST', `${base}/sprints/${sprints['PC Sprint 2'].sprint_id}/start`, { revision: 1 });
  check(a.status === 200, `start «PC Sprint 2» (${a.status})`);
  const small = await phone.newPage();
  small.on('pageerror', (e) => errors.push(e.message));
  // Anything the Content-Security-Policy refused (D61).
  small.on('console', (m) => { if (/Content Security Policy/.test(m.text())) errors.push(m.text()); });
  await small.goto(`${BASE}/projects/${project}`);
  await small.waitForSelector('.kcol[data-status]', { timeout: 15000 });
  await quiet(small);
  const wide = await small.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
  check(!wide, 'phone: the page does not scroll sideways');
  await small.screenshot({ path: `${OUT}/sprints-phone-board.png`, fullPage: true });
  await small.goto(`${BASE}/projects/${project}/sprints`);
  await small.waitForSelector('.sprint-card');
  await small.locator('.sprint-card', { hasText: 'PC Sprint 2' }).getByRole('button', { name: 'Cerrar' }).click();
  const box = await small.getByRole('dialog').boundingBox();
  check(box && box.x >= 0 && box.x + box.width <= 390, 'phone: the close dialog fits the screen');
  await small.screenshot({ path: `${OUT}/sprints-phone-close.png`, fullPage: true });

  check(errors.length === 0, `no page errors (${errors.join(' | ')})`);
  await browser.close();
  if (failures.length) {
    console.log(`\n${failures.length} failed`);
    process.exit(1);
  }
  console.log('\nall passed');
})();
