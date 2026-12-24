// Browser smoke test of the rules of a project (E2-6, D86), on the mounted
// page against the real server.
//
// It checks what the scenarios of `ceiba-ui` cannot: that the dialog of the
// rules opens with those of a new project and keeps what is pressed, that the
// real server follows them (an issue goes with its subtasks, a version with
// open issues is not released, a second sprint starts beside the active one)
// and that the board shows a button for each active sprint. On a phone
// (390 × 844) the page never scrolls sideways and the dialog fits.
//
// Needs a server on a new, empty database, serving the built interface, as
// `sprints.js` explains; it founds the organization itself, so it runs once
// per database:
//
//   node apps/web/smoke/rules.js <folder for the screenshots>
//
// The stories it walks, read by `apps/web/tests/mvp_traceability.rs` (D58):
// Covers: E2-6
const { chromium } = require('playwright');

const BASE = process.env.CEIBA_SMOKE_BASE || 'http://127.0.0.1:8080';
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

async function quiet(page) {
  await page.waitForLoadState('networkidle');
  await page.waitForTimeout(300);
}

(async () => {
  const browser = await chromium.launch();
  const account = { username: 'lucia.m', password: 'Clave-segura-1' };
  const api = await browser.newContext();
  const r = await api.request.post(`${BASE}/api/v1/organizations`, { data: {
    organization_name: 'Taller Norte', email: 'lucia@example.com', ...account,
  } });
  check(r.status() === 201, `found the organization (${r.status()})`);
  const org = (await r.json()).organization_id;

  const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, locale: 'es-ES' });
  const call = async (method, path, data) => {
    const response = await context.request.fetch(`${BASE}/api/v1${path}`, { method, data });
    const body = response.headers()['content-type']?.includes('json') ? await response.json() : null;
    return { status: response.status(), body };
  };
  await context.request.post(`${BASE}/api/v1/sessions`, { data: account });
  let a = await call('POST', `/organizations/${org}/projects`, { name: 'Portal de clientes', key: 'PC', template: 'scrum', language: 'es' });
  check(a.status === 201, `create the project (${a.status})`);
  const project = a.body.project_id;
  const base = `/organizations/${org}/projects/${project}`;
  // The workflow is prepared in reaction to the creation of the project.
  for (let i = 0; i < 50; i += 1) {
    if ((await call('GET', `${base}/workflow`)).status === 200) break;
    await new Promise((done) => setTimeout(done, 200));
  }
  const issues = {};
  const add = async (type, title, parent) => {
    a = await call('POST', `${base}/issues`, { type, title, parent_id: parent && issues[parent].issue_id });
    check(a.status === 201, `create «${title}» (${a.status})`);
    issues[a.body.key] = a.body;
  };
  await add('task', 'Revisar textos');
  await add('subtask', 'Portada', 'PC-1');
  await add('subtask', 'Contacto', 'PC-1');
  await add('task', 'Formulario');
  await add('subtask', 'Validar', 'PC-4');
  await add('task', 'Buscador');

  const errors = [];
  const watch = (page) => {
    page.on('pageerror', (e) => errors.push(e.message));
    // Anything the Content-Security-Policy refused (D61), and any read of
    // the state outside of a reactive context (Leptos).
    page.on('console', (m) => { if (/Content Security Policy|outside a reactive/.test(m.text())) errors.push(m.text()); });
  };
  const page = await context.newPage();
  watch(page);
  const dialog = page.getByRole('dialog');
  const boxes = dialog.locator('input[type=checkbox]');
  const pressed = () => boxes.evaluateAll((all) => all.map((box) => box.checked));
  const cards = async () => (await page.locator('.card').evaluateAll((all) => all.map((card) => card.getAttribute('aria-label').split(' ')[0]))).sort();
  const openBoard = async () => {
    await page.goto(`${BASE}/projects/${project}`);
    await page.waitForSelector('.kcol[data-status]');
    await quiet(page);
  };

  // An issue goes with its subtasks, and the confirmation says how many.
  await openBoard();
  await page.locator('.card[aria-label^="PC-1 "]').click();
  const panel = page.locator('.issue-panel');
  await panel.getByRole('button', { name: 'Eliminar', exact: true }).click();
  await panel.getByText('También se eliminan sus 2 subtareas.').waitFor();
  await page.screenshot({ path: `${OUT}/rules-delete.png`, fullPage: true });
  await panel.getByRole('button', { name: 'Sí, eliminar' }).click();
  await quiet(page);
  check(!(await cards()).some((key) => ['PC-1', 'PC-2', 'PC-3'].includes(key)), `the issue and its subtasks left the board: ${await cards()}`);
  const left = (await call('GET', `${base}/issues`)).body.issues.map((issue) => issue.key).sort();
  check(same(left, ['PC-4', 'PC-5', 'PC-6']), `and the server: ${left}`);

  // The rules of a new project, and the other ones.
  const rules = page.getByRole('button', { name: 'Reglas', exact: true });
  await rules.click();
  check(same(await pressed(), [false, true, true]), `the rules of a new project: ${await pressed()}`);
  for (const index of [0, 1, 2]) await boxes.nth(index).click();
  check(same(await pressed(), [true, false, false]), `the boxes keep what is pressed: ${await pressed()}`);
  await page.screenshot({ path: `${OUT}/rules-dialog.png`, fullPage: true });
  await dialog.getByRole('button', { name: 'Guardar reglas' }).click();
  await dialog.waitFor({ state: 'hidden' });
  check((await call('GET', base)).body.rules.parallel_sprints, 'the server has them');

  // Now PC-4 stays: it has a subtask.
  await page.locator('.card[aria-label^="PC-4 "]').click();
  await panel.getByRole('button', { name: 'Eliminar', exact: true }).click();
  await panel.getByText('Esta tarea tiene hijas.').waitFor();
  check(await panel.getByRole('button', { name: 'Sí, eliminar' }).count() === 0, 'with the rule off there is nothing to confirm');
  a = await call('DELETE', `${base}/issues/${issues['PC-4'].issue_id}?subtasks=1`);
  check(a.status === 409 && a.body.code === 'issue_has_children', `nor through the API (${a.status})`);
  await page.keyboard.press('Escape');

  // Two sprints at once, each with its button on the board.
  for (const [name, key] of [['Diseño', 'PC-4'], ['Código', 'PC-6']]) {
    a = await call('POST', `${base}/sprints`, { name, start_date: '2027-01-04', end_date: '2027-01-17' });
    const sprint = a.body.sprint_id;
    check(a.status === 201, `create the sprint «${name}» (${a.status})`);
    const issue = (await call('GET', `${base}/issues`)).body.issues.find((one) => one.key === key);
    a = await call('PUT', `${base}/issues/${issue.issue_id}`, { ...issue, sprint_id: sprint });
    check(a.status === 200, `put ${key} in it (${a.status})`);
  }
  // Opened again: the page had read the sprints before there were any.
  await page.goto(`${BASE}/projects/${project}/sprints`);
  for (const name of ['Diseño', 'Código']) {
    const row = page.locator('.sprint-card').filter({ hasText: name });
    await row.getByRole('button', { name: 'Iniciar' }).click();
    await dialog.getByRole('button', { name: 'Iniciar sprint' }).click();
    await dialog.waitFor({ state: 'hidden' });
    await quiet(page);
    check(await row.getByRole('button', { name: /Cerrar|Completar/ }).count() === 1, `«${name}» is active`);
  }
  await page.screenshot({ path: `${OUT}/rules-sprints.png`, fullPage: true });
  await page.getByRole('link', { name: 'Tablero' }).click();
  await page.waitForSelector('.card');
  await quiet(page);
  const scope = page.locator('.board-scope button');
  const names = await scope.allInnerTexts();
  check(names.length === 3 && names[0].includes('Diseño') && names[1].includes('Código'), `a button for each sprint, and all: ${names}`);
  check(same(await cards(), ['PC-4', 'PC-5']), `the first one is shown, with its subtask: ${await cards()}`);
  await scope.nth(1).click();
  await page.waitForTimeout(200);
  check(same(await cards(), ['PC-6']), `then the second: ${await cards()}`);
  check(same(await scope.evaluateAll((all) => all.map((one) => one.getAttribute('aria-pressed'))), ['false', 'true', 'false']), 'only its button is pressed');
  await page.screenshot({ path: `${OUT}/rules-board.png`, fullPage: true });

  // A version with open issues is not released.
  a = await call('POST', `${base}/versions`, { name: '1.0' });
  check(a.status === 201, `create the version (${a.status})`);
  const version = a.body.version_id;
  const issue = (await call('GET', `${base}/issues`)).body.issues.find((one) => one.key === 'PC-6');
  a = await call('PUT', `${base}/issues/${issue.issue_id}`, { ...issue, version_id: version });
  check(a.status === 200, `put PC-6 in it (${a.status})`);
  await page.goto(`${BASE}/projects/${project}/versions`);
  await page.locator('.sprint-card').getByRole('button', { name: 'Publicar' }).click();
  check(await dialog.locator('#release-to').count() === 0, 'it does not ask where the open ones go');
  await page.screenshot({ path: `${OUT}/rules-release.png`, fullPage: true });
  await dialog.getByRole('button', { name: 'Publicar versión' }).click();
  await page.getByText('Esta versión tiene tareas abiertas.').waitFor();
  check(await dialog.count() === 0, 'the page says why it was not released');

  // On a phone: no sideways scroll of the page, and the dialog fits.
  const phone = await browser.newContext({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, locale: 'en-US' });
  await phone.request.post(`${BASE}/api/v1/sessions`, { data: account });
  const small = await phone.newPage();
  watch(small);
  await small.goto(`${BASE}/projects/${project}`);
  await small.waitForSelector('.card');
  await quiet(small);
  check(!await small.evaluate(() => document.documentElement.scrollWidth > window.innerWidth), 'phone: the page does not scroll sideways');
  await small.screenshot({ path: `${OUT}/rules-phone-board.png`, fullPage: true });
  await small.getByRole('button', { name: 'Rules', exact: true }).click();
  const box = await small.getByRole('dialog').boundingBox();
  check(box && box.x >= 0 && box.x + box.width <= 390, 'phone: the dialog fits the screen');
  await small.screenshot({ path: `${OUT}/rules-phone.png`, fullPage: true });

  check(errors.length === 0, `no page errors (${errors.join(' | ')})`);
  await browser.close();
  if (failures.length) {
    console.log(`\n${failures.length} failed`);
    process.exit(1);
  }
  console.log('\nall passed');
})();
