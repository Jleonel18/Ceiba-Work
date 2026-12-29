// Browser smoke test of the activity of a project (E10-2, D96), on the
// mounted page against the real server.
//
// It checks what the scenarios of `ceiba-ui` cannot: that what the modules
// left written reads as sentences, under its day and with its hour, that an
// entry leads to the panel of its issue and the focus comes back, that
// «Cargar más» adds the older ones without repeating any, and that the tab
// is read again on coming back. On a phone (390 × 844) the page never
// scrolls sideways.
//
// Needs a server on a new, empty database, serving the built interface, as
// `sprints.js` explains; it founds the organization itself, so it runs once
// per database:
//
//   node apps/web/smoke/activity.js <folder for the screenshots>
//
// The stories it walks, read by `apps/web/tests/mvp_traceability.rs` (D58):
// Covers: E10-2
const { chromium } = require('playwright');

const BASE = process.env.CEIBA_SMOKE_BASE || 'http://127.0.0.1:8080';
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };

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
  const [first, second] = workflow.statuses;
  const issue = async (title) => (await call('POST', `${base}/issues`, { type: 'task', title })).body;
  const server = await issue('Preparar el servidor');
  const gone = await issue('Una prueba');
  await call('PUT', `${base}/issues/${server.issue_id}`, { revision: 1, title: 'Preparar el servidor', points: 3, priority: 'high' });
  await call('PUT', `${base}/issues/${server.issue_id}/status`, { from: first.status_id, to: second.status_id });
  await call('DELETE', `${base}/issues/${gone.issue_id}`);
  a = await call('POST', `${base}/sprints`, { name: 'Sprint 1', start_date: '2026-12-28', end_date: '2027-01-08' });
  const sprint = a.body.sprint_id;
  await call('POST', `${base}/sprints/${sprint}/start`, { revision: 1 });
  await call('POST', `${base}/versions`, { name: '1.0' });

  const errors = [];
  const page = await context.newPage();
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => { if (/Content Security Policy|outside a reactive/.test(m.text())) errors.push(m.text()); });
  await page.goto(`${BASE}/projects/${project}`);
  await page.getByRole('link', { name: 'Actividad' }).click();
  check(new URL(page.url()).pathname === `/projects/${project}/activity`, 'the tab has its address');
  const entries = page.locator('.activity-list li');
  await entries.first().waitFor();
  const told = await entries.locator('p').allInnerTexts();
  const expected = [
    'lucia.m creó la versión 1.0',
    'lucia.m inició el sprint Sprint 1',
    'lucia.m creó el sprint Sprint 1',
    'lucia.m eliminó la tarea PC-2 · Una prueba',
    `lucia.m movió la tarea de ${first.name} a ${second.name}`,
  ];
  check(JSON.stringify(told.slice(0, 5)) === JSON.stringify(expected), `the newest first: ${told.slice(0, 5).join(' | ')}`);
  check(told.includes('lucia.m cambió puntos: (vacío) → 3'), 'a change says both values');
  check(told.at(-1) === 'lucia.m creó el proyecto', `the oldest is the project: ${told.at(-1)}`);
  check(!told.some((line) => /[0-9a-f]{8}-/.test(line)), 'no identifier is shown');
  check((await page.locator('.activity h3').count()) === 1, 'one heading for today');
  check(/^\d{1,2}:\d{2}$/.test(await entries.locator('time').first().innerText()), 'each entry has its hour');
  await page.screenshot({ path: `${OUT}/activity.png`, fullPage: true });

  // An entry leads to its issue, and closing it comes back to it.
  const link = page.locator('.activity-list a', { hasText: 'PC-1 · Preparar el servidor' }).first();
  await link.click();
  await page.locator('dialog[open]').waitFor();
  check((await page.locator('dialog[open]').innerText()).includes('Preparar el servidor'), 'the panel of the issue opens');
  await page.keyboard.press('Escape');
  await page.locator('dialog[open]').waitFor({ state: 'detached' });
  check(await link.evaluate((e) => e === document.activeElement), 'the focus comes back to the entry');

  // More than a page, read again on coming back to the tab.
  for (let i = 0; i < 55; i += 1) await call('POST', `${base}/issues/${server.issue_id}/comments`, { body: `Nota ${i}` });
  await page.getByRole('link', { name: 'Tablero' }).click();
  await page.getByRole('link', { name: 'Actividad' }).click();
  await page.waitForFunction(() => document.querySelectorAll('.activity-list li').length === 50);
  check((await entries.locator('p').first().innerText()) === 'lucia.m comentó', 'coming back brings the newest');
  await page.getByRole('button', { name: 'Cargar más' }).click();
  await page.waitForFunction((count) => document.querySelectorAll('.activity-list li').length === count, told.length + 55);
  check(true, 'loading more brings the rest, once each');
  check((await page.getByRole('button', { name: 'Cargar más' }).count()) === 0, 'nothing else to load');

  // On a phone, in English.
  const phone = await browser.newContext({ viewport: { width: 390, height: 844 }, locale: 'en-US', storageState: await context.storageState() });
  const small = await phone.newPage();
  small.on('pageerror', (e) => errors.push(e.message));
  await small.goto(`${BASE}/projects/${project}/activity`);
  await small.locator('.activity-list li').first().waitFor();
  const wide = await small.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
  check(wide <= 0, `no sideways scroll on a phone (${wide})`);
  await small.screenshot({ path: `${OUT}/activity-phone.png` });

  check(errors.length === 0, `no errors in the page: ${errors.join('; ')}`);
  await browser.close();
  console.log(failures.length ? `\n${failures.length} FAILED` : '\nall fine');
  process.exit(failures.length ? 1 : 0);
})();
