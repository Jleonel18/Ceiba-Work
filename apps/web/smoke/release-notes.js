// Browser smoke test of the release notes (E7-2, D85), on the mounted page
// against the real server.
//
// It checks what the scenarios of `ceiba-ui` cannot: that the dialog shows
// the notes of a draft and of a released version, that the Markdown reaches
// the clipboard of the browser in the language of the page, that a browser
// that refuses says so, and that many issues scroll inside the dialog with
// the button always in sight, on desktop and on a phone (390 × 844).
//
// Needs a server on a new, empty database, serving the built interface, as
// `sprints.js` explains; it founds the organization itself, so it runs once
// per database:
//
//   node apps/web/smoke/release-notes.js <folder for the screenshots>
//
// The stories it walks, read by `apps/web/tests/mvp_traceability.rs` (D58):
// Covers: E7-2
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
  const create = async (path, data) => {
    const made = await call('POST', `${base}${path}`, data);
    check(made.status === 201, `create «${data.title || data.name}» (${made.status})`);
    return made.body;
  };
  const version = await create('/versions', { name: '1.0', description: 'Primera entrega' });
  const titles = [
    ['story', 'Entrar con contraseña'], ['bug', 'El *botón* de salir no responde'], ['epic', 'Acceso'], ['task', 'Revisar los textos'],
  ];
  for (let i = 1; i <= 24; i += 1) titles.push(['task', `Pantalla ${i}`]);
  const issues = [];
  for (const [type, title] of titles) {
    const issue = await create('/issues', { type, title });
    a = await call('PUT', `${base}/issues/${issue.issue_id}`, { revision: 1, title, version_id: version.version_id });
    check(a.status === 200, `put ${issue.key} in 1.0 (${a.status})`);
    issues.push(issue);
  }
  // All done but PC-4.
  for (const issue of issues) {
    if (issue.key === 'PC-4') continue;
    a = await call('PUT', `${base}/issues/${issue.issue_id}/status`, { from: statusId('Por hacer'), to: statusId('Hecho') });
    if (a.status !== 200) check(false, `finish ${issue.key} (${a.status})`);
  }

  const errors = [];
  const watch = (page) => {
    page.on('pageerror', (e) => errors.push(e.message));
    // Anything the Content-Security-Policy refused (D61), and any read of
    // the state outside of a reactive context (Leptos).
    page.on('console', (m) => { if (/Content Security Policy|outside a reactive/.test(m.text())) errors.push(m.text()); });
  };
  await context.grantPermissions(['clipboard-read', 'clipboard-write'], { origin: BASE });
  const page = await context.newPage();
  watch(page);
  await page.goto(`${BASE}/projects/${project}/versions`);
  const dialog = page.getByRole('dialog');
  const copied = () => page.evaluate(() => navigator.clipboard.readText());

  // The draft.
  await page.getByRole('button', { name: 'Notas' }).click();
  await dialog.locator('.notes-group').first().waitFor();
  check(same(await dialog.locator('h4').allInnerTexts(), ['Épicas', 'Historias', 'Tareas', 'Errores']), 'the groups, in order');
  let text = await dialog.innerText();
  check(/Borrador/.test(text) && text.includes('Falta 1 tarea por terminar'), 'it is a draft, and says how many are left');
  check(!text.includes('PC-4 ') && text.includes('PC-2 · El *botón* de salir no responde'), 'what is not done is left out');
  const inSight = async (where, box) => {
    const button = await where.getByRole('button', { name: /Markdown/ }).boundingBox();
    return button && button.y >= 0 && button.y + button.height <= box.height && button.x + button.width <= box.width;
  };
  check(await inSight(dialog, { width: 1280, height: 800 }), 'with many issues, the button to copy is in sight');
  await page.screenshot({ path: `${OUT}/notes-draft.png` });
  await dialog.getByRole('button', { name: 'Copiar en Markdown' }).click();
  await dialog.getByRole('button', { name: 'Copiado' }).waitFor();
  const draft = await copied();
  check(draft.startsWith('# Portal de clientes 1.0\n\nPrimera entrega\n\n## Épicas\n\n- PC-3 · Acceso\n\n## Historias\n\n- PC-1 · Entrar con contraseña\n'), 'the Markdown copied');
  check(draft.endsWith('## Errores\n\n- PC-2 · El \\*botón\\* de salir no responde\n'), 'what people wrote is escaped');
  await page.keyboard.press('Escape');
  await dialog.waitFor({ state: 'detached' });
  check(true, 'Escape closes it');

  // Finished meanwhile elsewhere: in the notes without reloading the page.
  a = await call('PUT', `${base}/issues/${issues[3].issue_id}/status`, { from: statusId('Por hacer'), to: statusId('Hecho') });
  check(a.status === 200, `finish PC-4 (${a.status})`);
  await page.getByRole('button', { name: 'Notas' }).click();
  await dialog.getByText('Revisar los textos').waitFor();
  check(!/Falta/.test(await dialog.innerText()), 'nothing is left');
  await page.keyboard.press('Escape');

  // Released, and one reopened afterwards.
  await page.getByRole('button', { name: 'Publicar' }).click();
  await dialog.getByRole('button', { name: 'Publicar versión' }).click();
  await quiet(page);
  a = await call('PUT', `${base}/issues/${issues[1].issue_id}/status`, { from: statusId('Hecho'), to: statusId('Por hacer') });
  check(a.status === 200, `reopen PC-2 (${a.status})`);
  await page.getByRole('button', { name: 'Notas' }).click();
  await quiet(page);
  text = await dialog.innerText();
  check(/Publicada el/.test(text) && !/Borrador/.test(text), 'it says when it was released');
  check(text.includes('PC-2 · '), 'what was delivered stays, even reopened');
  await dialog.getByRole('button', { name: 'Copiar en Markdown' }).click();
  await dialog.getByRole('button', { name: 'Copiado' }).waitFor();
  check(/^# Portal de clientes 1\.0\n\nPublicada el .+\n\nPrimera entrega\n/.test(await copied()), 'the date goes in the Markdown');
  await page.screenshot({ path: `${OUT}/notes-released.png` });

  // On a phone, in English, in a browser that does not let it copy.
  const phone = await browser.newContext({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, locale: 'en-US' });
  await phone.request.post(`${BASE}/api/v1/sessions`, { data: account });
  await phone.addInitScript(() => { navigator.clipboard.writeText = () => Promise.reject(new Error('no')); });
  const small = await phone.newPage();
  watch(small);
  await small.goto(`${BASE}/projects/${project}/versions`);
  await small.getByRole('button', { name: 'Notes' }).click();
  const sheet = small.getByRole('dialog');
  await sheet.locator('.notes-group').first().waitFor();
  await quiet(small);
  const box = await sheet.boundingBox();
  check(box.x >= 0 && box.x + box.width <= 390, 'phone: the dialog fits the screen');
  check(await inSight(sheet, { width: 390, height: 844 }), 'phone: the button to copy is in sight');
  check(!await small.evaluate(() => document.documentElement.scrollWidth > window.innerWidth), 'phone: the page does not scroll sideways');
  await small.screenshot({ path: `${OUT}/notes-phone.png` });
  await sheet.getByRole('button', { name: 'Copy as Markdown' }).click();
  await sheet.getByText("It couldn't be copied.").waitFor();
  const said = await sheet.getByText("It couldn't be copied.").boundingBox();
  check(said && said.y >= 0 && said.y + said.height <= 844, 'phone: a refused copy is said in sight, without scrolling');
  await small.screenshot({ path: `${OUT}/notes-phone-refused.png` });

  check(errors.length === 0, `no page errors (${errors.join(' | ')})`);
  await browser.close();
  if (failures.length) {
    console.log(`\n${failures.length} failed`);
    process.exit(1);
  }
  console.log('\nall passed');
})();
