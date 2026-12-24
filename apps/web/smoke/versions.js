// Browser smoke test of the versions of a project (E7-1, D84), on the
// mounted page against the real server.
//
// It checks what the scenarios of `ceiba-ui` cannot: that the dialog creates
// and edits a version keeping the focus while it is typed in, that the panel
// of an issue puts it in a version, also when the versions arrive after the
// form opens, that a release says where the open issues go, and that the
// server's delivery hands `VersionReleased` to the reaction of issues, which
// moves them while the finished ones stay. On a phone (390 × 844) the page
// never scrolls sideways and the dialog fits.
//
// Needs a server on a new, empty database, serving the built interface, as
// `sprints.js` explains; it founds the organization itself, so it runs once
// per database:
//
//   node apps/web/smoke/versions.js <folder for the screenshots>
//
// The stories it walks, read by `apps/web/tests/mvp_traceability.rs` (D58):
// Covers: E7-1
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
  let r = await api.request.post(`${BASE}/api/v1/organizations`, { data: {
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
  let workflow;
  for (let i = 0; i < 50 && !workflow; i += 1) {
    a = await call('GET', `${base}/workflow`);
    if (a.status === 200) workflow = a.body;
    else await new Promise((done) => setTimeout(done, 200));
  }
  const statusId = (name) => workflow.statuses.find((status) => status.name === name).status_id;
  const issues = {};
  for (const [type, title] of [['epic', 'Acceso'], ['task', 'Revisar textos']]) {
    a = await call('POST', `${base}/issues`, { type, title });
    check(a.status === 201, `create «${title}» (${a.status})`);
    issues[a.body.key] = a.body;
  }

  const errors = [];
  const watch = (page) => {
    page.on('pageerror', (e) => errors.push(e.message));
    // Anything the Content-Security-Policy refused (D61), and any read of
    // the state outside of a reactive context (Leptos).
    page.on('console', (m) => { if (/Content Security Policy|outside a reactive/.test(m.text())) errors.push(m.text()); });
  };
  const page = await context.newPage();
  watch(page);
  await page.goto(`${BASE}/projects/${project}/versions`);
  const rows = page.locator('.sprint-card');
  const names = () => rows.locator('h3').allInnerTexts();

  // Creating two, typing key by key as a person does (D67).
  await page.getByText('Aún no hay versiones').waitFor();
  await page.getByRole('button', { name: 'Crear versión' }).click();
  for (const [field, text] of [['#version-name', '1.0'], ['#version-description', 'La primera entrega']]) {
    await page.locator(field).click();
    await page.keyboard.type(text);
    check((await page.locator(field).inputValue()) === text, `${field} keeps what is typed`);
    check(await page.locator(field).evaluate((e) => e === document.activeElement), `${field} keeps the focus`);
  }
  await page.locator('#version-date').fill('2027-01-15');
  await page.screenshot({ path: `${OUT}/versions-new.png`, fullPage: true });
  await page.getByRole('button', { name: 'Guardar' }).click();
  await rows.first().waitFor();
  await page.getByRole('button', { name: 'Crear versión' }).click();
  await page.locator('#version-name').fill('1.0');
  await page.getByRole('button', { name: 'Guardar' }).click();
  await page.getByText('Ya hay otra versión con ese nombre.').waitFor();
  check(true, 'a name already taken is said beside the name');
  await page.locator('#version-name').fill('1.2');
  await page.getByRole('button', { name: 'Guardar' }).click();
  await quiet(page);
  check(same(await names(), ['1.0', '1.2']), `the versions created: ${await names()}`);
  const first = await rows.first().innerText();
  check(first.includes('La primera entrega') && /Prevista el 15 ene/.test(first), `the row says it all: ${first.replace(/\n/g, ' · ')}`);

  // Editing.
  await rows.filter({ hasText: '1.2' }).getByRole('button', { name: 'Editar' }).click();
  check((await page.locator('#version-name').inputValue()) === '1.2', 'the dialog opens with the name it has');
  await page.locator('#version-name').fill('1.1');
  await page.getByRole('button', { name: 'Guardar' }).click();
  await quiet(page);
  check(same(await names(), ['1.0', '1.1']), `the version renamed: ${await names()}`);

  // The version of an epic and of a task, from their panels.
  await page.getByRole('link', { name: 'Tablero' }).click();
  await page.waitForSelector('.kcol[data-status]');
  await quiet(page);
  for (const key of ['PC-1', 'PC-2']) {
    await page.locator(`.card[aria-label^="${key} "]`).click();
    await page.getByRole('button', { name: 'Editar', exact: true }).click();
    const select = page.locator('#edit-version');
    const options = await select.locator('option').allInnerTexts();
    check(same(options, ['Sin versión', '1.0', '1.1']), `${key}: the versions offered: ${options}`);
    await select.selectOption({ label: '1.0' });
    await page.locator('#edit-title').fill(`${issues[key].title} ya`);
    check((await select.locator('option:checked').innerText()) === '1.0', `${key}: typing leaves the version chosen`);
    if (key === 'PC-1') await page.screenshot({ path: `${OUT}/versions-edit.png`, fullPage: true });
    await page.getByRole('button', { name: 'Guardar' }).click();
    await quiet(page);
    check(/Versión\s*1\.0/i.test(await page.locator('.issue-panel .facts').innerText()), `${key}: the panel shows its version`);
    await page.keyboard.press('Escape');
  }

  // With the versions late, the form keeps the version of the issue.
  let release;
  const held = new Promise((done) => { release = done; });
  await page.route('**/versions', async (route) => { await held; await route.continue(); });
  await page.reload();
  await page.waitForSelector('.card');
  await page.locator('.card[aria-label^="PC-1 "]').click();
  await page.getByRole('button', { name: 'Editar', exact: true }).click();
  const late = page.locator('#edit-version option:checked');
  check((await late.innerText()) === '…', `without the versions its name is not known: ${await late.innerText()}`);
  release();
  await quiet(page);
  check((await late.innerText()) === '1.0', `the versions arrive and its own stays chosen: ${await late.innerText()}`);
  await page.unroute('**/versions');
  await page.keyboard.press('Escape');

  // PC-2 finished, and 1.0 released with what is open to 1.1.
  a = await call('PUT', `${base}/issues/${issues['PC-2'].issue_id}/status`, { from: statusId('Por hacer'), to: statusId('Hecho') });
  check(a.status === 200, `finish PC-2 (${a.status})`);
  await page.goto(`${BASE}/projects/${project}/versions`);
  await rows.filter({ hasText: '1.0' }).getByRole('button', { name: 'Publicar' }).click();
  const dialog = page.getByRole('dialog');
  check((await dialog.innerText()).includes('Las tareas terminadas se quedan en esta versión.'), 'the confirmation says what stays');
  const to = dialog.locator('#release-to');
  check(same(await to.locator('option').allInnerTexts(), ['Ninguna versión', '1.1']), 'what is open may go to 1.1 or to none');
  await to.selectOption({ label: '1.1' });
  await page.waitForTimeout(200);
  check((await to.locator('option:checked').innerText()) === '1.1', 'the chosen destination stays chosen');
  await page.screenshot({ path: `${OUT}/versions-release.png`, fullPage: true });
  await dialog.getByRole('button', { name: 'Publicar versión' }).click();
  await quiet(page);
  check(same(await names(), ['1.1', '1.0']), `the released one goes last: ${await names()}`);
  const last = rows.last();
  check(/Publicada el/.test(await last.innerText()) && same(await last.getByRole('button').allInnerTexts(), ['Notas']), 'it says when it was released, and only its notes are left to open');
  await page.screenshot({ path: `${OUT}/versions-released.png`, fullPage: true });

  // The reaction of issues, through the delivery of the server.
  const versions = (await call('GET', `${base}/versions`)).body.versions;
  const versionId = (name) => versions.find((version) => version.name === name).version_id;
  let moved;
  for (let i = 0; i < 30; i += 1) {
    moved = (await call('GET', `${base}/issues`)).body.issues;
    if (moved.find((issue) => issue.key === 'PC-1').version_id === versionId('1.1')) break;
    await new Promise((done) => setTimeout(done, 200));
  }
  const versionOf = (key) => moved.find((issue) => issue.key === key).version_id;
  check(versionOf('PC-1') === versionId('1.1'), 'the open PC-1 went to 1.1');
  check(versionOf('PC-2') === versionId('1.0'), 'the finished PC-2 stayed in 1.0');

  // The history names the versions; the finished issue keeps its own.
  await page.getByRole('link', { name: 'Tablero' }).click();
  await page.waitForSelector('.card');
  await quiet(page);
  await page.locator('.card[aria-label^="PC-1 "]').click();
  await page.locator('#issue-history-tab').click();
  await page.getByText('cambió versión: 1.0 → 1.1').waitFor();
  check(true, 'the history says where it went');
  await page.keyboard.press('Escape');
  await page.locator('.card[aria-label^="PC-2 "]').click();
  await page.getByRole('button', { name: 'Editar', exact: true }).click();
  await page.locator('#edit-title').fill('Revisar textos');
  await page.getByRole('button', { name: 'Guardar' }).click();
  await quiet(page);
  check(/Versión\s*1\.0/i.test(await page.locator('.issue-panel .facts').innerText()), 'an issue of a released version is still edited, and stays in it');

  // On a phone: no sideways scroll of the page, and the dialog fits.
  const phone = await browser.newContext({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, locale: 'en-US' });
  await phone.request.post(`${BASE}/api/v1/sessions`, { data: account });
  const small = await phone.newPage();
  watch(small);
  await small.goto(`${BASE}/projects/${project}/versions`);
  await small.waitForSelector('.sprint-card');
  await quiet(small);
  check(!await small.evaluate(() => document.documentElement.scrollWidth > window.innerWidth), 'phone: the page does not scroll sideways');
  await small.screenshot({ path: `${OUT}/versions-phone.png`, fullPage: true });
  await small.getByRole('button', { name: 'Release', exact: true }).click();
  const box = await small.getByRole('dialog').boundingBox();
  check(box && box.x >= 0 && box.x + box.width <= 390, 'phone: the release dialog fits the screen');
  await small.screenshot({ path: `${OUT}/versions-phone-release.png`, fullPage: true });

  check(errors.length === 0, `no page errors (${errors.join(' | ')})`);
  await browser.close();
  if (failures.length) {
    console.log(`\n${failures.length} failed`);
    process.exit(1);
  }
  console.log('\nall passed');
})();
