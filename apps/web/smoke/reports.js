// Browser smoke test of the reports of a project (E10-1, D97), on the
// mounted page against the real server.
//
// It checks what the scenarios of `ceiba-ui` cannot: that the burndown is
// drawn inside its chart and says each change to the pointer, to the arrow
// keys and in its table, that the bars are as long as their numbers, that
// another sprint and another measure change what is on screen, and that
// what is done meanwhile shows on coming back. On a phone (390 × 844) the
// page never scrolls sideways.
//
// Needs a server on a new, empty database, serving the built interface, as
// `sprints.js` explains; it founds the organization itself, so it runs once
// per database:
//
//   node apps/web/smoke/reports.js <folder for the screenshots>
//
// The stories it walks, read by `apps/web/tests/mvp_traceability.rs` (D58):
// Covers: E10-1
const { chromium } = require('playwright');

const BASE = process.env.CEIBA_SMOKE_BASE || 'http://127.0.0.1:8080';
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };
const day = (after) => new Date(Date.now() + after * 86400000).toISOString().slice(0, 10);

(async () => {
  const browser = await chromium.launch();
  const account = { username: 'lucia.m', password: 'Clave-segura-1' };
  const api = await browser.newContext();
  let r = await api.request.post(`${BASE}/api/v1/organizations`, { data: {
    organization_name: 'Taller Norte', email: 'lucia@example.com', ...account,
  } });
  check(r.status() === 201, `found the organization (${r.status()})`);
  const { organization_id: org, account_id: lucia } = await r.json();

  const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, locale: 'es-ES', deviceScaleFactor: 2 });
  const call = async (method, path, data) => {
    const response = await context.request.fetch(`${BASE}/api/v1${path}`, { method, data });
    const body = response.headers()['content-type']?.includes('json') ? await response.json() : null;
    if (response.status() >= 400) check(false, `${method} ${path}: ${response.status()} ${JSON.stringify(body)}`);
    return body;
  };
  await context.request.post(`${BASE}/api/v1/sessions`, { data: account });
  const project = (await call('POST', `/organizations/${org}/projects`, { name: 'Portal de clientes', key: 'PC', template: 'scrum', language: 'es' })).project_id;
  const base = `/organizations/${org}/projects/${project}`;

  const errors = [];
  const page = await context.newPage();
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => { if (/Content Security Policy|outside a reactive/.test(m.text())) errors.push(m.text()); });
  await page.goto(`${BASE}/projects/${project}`);
  await page.getByRole('link', { name: 'Informes' }).click();
  await page.getByText('Todavía no ha empezado ningún sprint.').waitFor();
  check(new URL(page.url()).pathname === `/projects/${project}/reports`, 'the tab has its address');
  check(await page.getByText('Todavía no hay tareas en este proyecto.').isVisible(), 'without issues it says so');
  await page.screenshot({ path: `${OUT}/reports-empty.png`, fullPage: true });

  // The workflow is prepared in reaction to the creation of the project.
  let workflow;
  for (let i = 0; i < 50 && !workflow; i += 1) {
    const response = await context.request.get(`${BASE}/api/v1${base}/workflow`);
    if (response.status() === 200) workflow = await response.json();
    else await new Promise((done) => setTimeout(done, 200));
  }
  const first = workflow.statuses[0];
  const done = workflow.statuses.find((one) => one.category === 'done');
  const issue = async (type, title, points, mine, sprint) => {
    const { issue_id: id } = await call('POST', `${base}/issues`, { type, title });
    await call('PUT', `${base}/issues/${id}`, { revision: 1, title, points, sprint_id: sprint, ...(mine ? { assignee_id: lucia } : {}) });
    return id;
  };
  const finish = (id) => call('PUT', `${base}/issues/${id}/status`, { from: first.status_id, to: done.status_id });
  const sprint = async (name) => (await call('POST', `${base}/sprints`, { name, start_date: day(0), end_date: day(10) })).sprint_id;

  const one = await sprint('Sprint 1');
  const works = [await issue('story', 'Entrar con el correo', 5, true, one), await issue('task', 'Preparar el servidor', 3, true, one), await issue('bug', 'El menú no se cierra', 2, false, one)];
  await call('POST', `${base}/sprints/${one}/start`, { revision: 1 });
  await finish(works[0]);
  await finish(works[1]);
  const two = await sprint('Sprint 2 · Pagos y facturas de los clientes');
  await call('POST', `${base}/sprints/${one}/close`, { revision: 2, move_to: two });
  const more = [await issue('story', 'Pagar con tarjeta', 8, true, two), await issue('task', 'Enviar la factura', 3, false, two)];
  await call('POST', `${base}/sprints/${two}/start`, { revision: 1 });
  await finish(more[1]);

  // What was done since, on coming back.
  await page.getByRole('link', { name: 'Tablero' }).click();
  await page.getByRole('link', { name: 'Informes' }).click();
  await page.locator('.plot-area').waitFor();
  const sheet = (name) => page.locator('.sheet', { has: page.getByRole('heading', { name }) });
  const figure = (name) => sheet(name).locator('.figure').innerText();
  const said = await figure(/Burndown/);
  check(said.startsWith('Por terminar: 10 puntos · Acaba el '), `the open sprint, in points: ${said}`);
  const inside = await page.locator('.plot-area').evaluate((area) => {
    const box = area.getBoundingClientRect();
    return [...area.querySelectorAll('path')].every((path) => {
      const one = path.getBoundingClientRect();
      return one.left >= box.left - 2 && one.right <= box.right + 2 && one.top >= box.top - 2 && one.bottom <= box.bottom + 2;
    });
  });
  check(inside, 'the lines stay inside the chart');
  check((await page.locator('.plot-dates span').count()) <= 6, 'a few dates');

  // Each change, to the pointer and to the keys.
  const area = page.locator('.plot-area');
  const tip = page.locator('.plot-tip');
  await area.hover();
  check(/10\s*Lo que queda/.test(await tip.innerText()), `the pointer reads a change: ${(await tip.innerText()).replace(/\s+/g, ' ')}`);
  await page.screenshot({ path: `${OUT}/reports.png`, fullPage: true });
  await page.mouse.move(0, 0);
  check((await tip.count()) === 0, 'and leaves nothing behind');
  await area.focus();
  await page.keyboard.press('Home');
  check(/13\s*Lo que queda\s*13\s*Ritmo ideal/.test(await tip.innerText()), `the keys read the start: ${(await tip.innerText()).replace(/\s+/g, ' ')}`);
  await page.keyboard.press('End');
  check(/10\s*Lo que queda/.test(await tip.innerText()), 'and the last change');
  await page.keyboard.press('Escape');
  check((await tip.count()) === 0, 'Escape puts it away');
  await page.getByText('Ver los datos por día').click();
  const days = await page.locator('.plot-data tbody tr').allInnerTexts();
  check(/^Al empezar\s+13$/.test(days[0]) && /\s10$/.test(days[days.length - 1]), `its table: ${days.join(' | ').replace(/\s+/g, ' ')}`);

  // The bars are as long as their numbers.
  const velocity = sheet('Velocidad');
  check((await figure('Velocidad')) === 'Media terminada por sprint: 8 puntos', `the velocity: ${await figure('Velocidad')}`);
  check((await velocity.locator('tbody td').allInnerTexts()).join() === '10,8', 'committed and completed');
  const [committed, completed] = await velocity.locator('tbody .rp-bar').evaluateAll((bars) => bars.map((bar) => bar.getBoundingClientRect().width));
  check(Math.abs(completed / committed - 0.8) < 0.02, `the bars say the same: ${completed / committed}`);
  const people = page.locator('.rtable', { has: page.locator('caption', { hasText: 'Por persona' }) });
  const shares = (await people.locator('tbody tr').allInnerTexts()).map((row) => row.replace(/\s+/g, ' ').trim());
  check(shares.join('|') === 'lucia.m 1 2|Sin asignar 1 1', `by person: ${shares.join('|')}`);
  const fits = await page.locator('.rp-bars').evaluateAll((all) => all.every((bars) => bars.scrollWidth <= bars.clientWidth + 1));
  check(fits, 'no bar goes out of its row');

  // Another measure, and another sprint.
  await page.getByRole('button', { name: 'Tareas', exact: true }).click();
  check((await figure(/Burndown/)).startsWith('Por terminar: 2 tareas · '), `in issues: ${await figure(/Burndown/)}`);
  await page.locator('#report-sprint').selectOption({ label: 'Sprint 1' });
  await page.getByRole('heading', { name: 'Burndown · Sprint 1' }).waitFor();
  check((await figure(/Burndown/)).startsWith('Sin terminar al cerrar: 1 tarea · Se cerró el '), `the closed one: ${await figure(/Burndown/)}`);
  check((await page.locator('#report-sprint').inputValue()) === one, 'the choice says which one is shown');

  // On a phone, in English.
  const phone = await browser.newContext({ viewport: { width: 390, height: 844 }, locale: 'en-US', deviceScaleFactor: 2, storageState: await context.storageState() });
  const small = await phone.newPage();
  small.on('pageerror', (e) => errors.push(e.message));
  await small.goto(`${BASE}/projects/${project}/reports`);
  await small.locator('.plot-area').waitFor();
  const wide = await small.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
  check(wide <= 0, `no sideways scroll on a phone (${wide})`);
  await small.locator('.plot-area').focus();
  await small.keyboard.press('End');
  const kept = await small.locator('.plot-tip').evaluate((tip) => {
    const box = tip.getBoundingClientRect();
    return box.left >= 0 && box.right <= innerWidth;
  });
  check(kept, 'what a change says fits on a phone');
  await small.screenshot({ path: `${OUT}/reports-phone.png`, fullPage: true });

  check(errors.length === 0, `no errors in the page: ${errors.join('; ')}`);
  await browser.close();
  console.log(failures.length ? `\n${failures.length} FAILED` : '\nall fine');
  process.exit(failures.length ? 1 : 0);
})();
