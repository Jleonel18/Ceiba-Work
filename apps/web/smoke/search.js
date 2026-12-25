// Browser smoke test of the list of a project (E8-1 to E8-5, D87, D88, D89),
// on the mounted page against the real server.
//
// It checks what the scenarios of `ceiba-ui` cannot: that the real server
// answers what is typed, that a filter and the columns stay after loading
// the page again, that the boxes of the rows change and delete issues, that
// the browser downloads the exported file with its mark and its separator,
// that a file of the disk is read, looked at and imported, with what it says
// drawn as text, and that the focus follows each step. On a phone
// (390 × 844) the page never scrolls sideways and the dialogs fit.
//
// Needs a server on a new, empty database, serving the built interface, as
// `sprints.js` explains; it founds the organization itself, so it runs once
// per database:
//
//   node apps/web/smoke/search.js <folder for the screenshots>
//
// The stories it walks, read by `apps/web/tests/mvp_traceability.rs` (D58):
// Covers: E8-1, E8-2, E8-3, E8-4, E8-5
const { readFileSync } = require('fs');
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
  for (const [type, title] of [['task', 'Pantalla de pago'], ['bug', '=1+1; cobro duplicado'], ['task', 'Recibo por correo'], ['story', 'Entrar con el correo']]) {
    a = await call('POST', `${base}/issues`, { type, title });
    check(a.status === 201, `create «${title}» (${a.status})`);
  }
  const stored = async () => (await call('GET', `${base}/issues`)).body.issues;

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
  const button = (name) => page.getByRole('button', { name, exact: true });
  const inside = (name) => dialog.getByRole('button', { name, exact: true });
  const keys = () => page.locator('.list-table tbody tr').evaluateAll((all) => all.map((row) => row.innerText.match(/PC-\d+/)[0]));
  const heads = () => page.locator('.list-table thead th').allInnerTexts();
  const focused = () => page.evaluate(() => document.activeElement.id || document.activeElement.textContent.trim());
  const query = page.locator('#list-query');
  const search = async (text) => {
    await query.fill(text);
    await page.keyboard.press('Enter');
    await quiet(page);
  };
  const open = async () => {
    await page.goto(`${BASE}/projects/${project}`);
    await page.getByRole('link', { name: 'Lista' }).click();
    await page.waitForSelector('.list-table tbody tr');
    await quiet(page);
  };

  // Searching, in Spanish and in English, and a mistake.
  await open();
  check((await keys()).length === 4, `every issue: ${await keys()}`);
  await search('type = task ORDER BY title DESC');
  check(same(await keys(), ['PC-3', 'PC-1']), `a query in English: ${await keys()}`);
  check((await query.inputValue()).startsWith('tipo = tarea ORDENAR POR'), `read in Spanish: ${await query.inputValue()}`);
  await search('titulo ~ "CORREO"');
  check(same((await keys()).sort(), ['PC-3', 'PC-4']), `without accents or capitals: ${await keys()}`);
  await search('color = rojo');
  const mistake = await page.locator('#list-query-said').innerText();
  check(mistake.includes('Ese campo no existe. En «color».'), `the mistake is said, and where: ${mistake}`);
  await page.screenshot({ path: `${OUT}/search-mistake.png`, fullPage: true });

  // The columns and a shared filter stay.
  await search('tipo = tarea');
  await button('Columnas').click();
  await dialog.getByRole('checkbox', { name: 'Etiquetas' }).click();
  await page.screenshot({ path: `${OUT}/search-columns.png`, fullPage: true });
  await inside('Listo').click();
  check((await heads()).some((head) => /etiquetas/i.test(head)), `the column is there: ${await heads()}`);
  await button('Guardar filtro').click();
  await dialog.locator('#filter-name').fill('Solo tareas');
  await dialog.locator('input[type=checkbox]').click();
  await page.screenshot({ path: `${OUT}/search-filter.png`, fullPage: true });
  await dialog.locator('button[type=submit]').click();
  await dialog.waitFor({ state: 'hidden' });
  await open();
  await page.locator('.list-filter').filter({ hasText: 'Solo tareas' }).click();
  await quiet(page);
  check(same((await keys()).sort(), ['PC-1', 'PC-3']), `the filter runs its query: ${await keys()}`);
  check((await heads()).some((head) => /etiquetas/i.test(head)), 'and shows its columns');

  // Two issues at once.
  const row = (key) => page.getByRole('checkbox', { name: new RegExp(`^Seleccionar ${key} `) });
  await row('PC-1').click();
  await row('PC-3').click();
  await button('Cambiar').click();
  await dialog.locator('#bulk-add').fill('dinero, web');
  await dialog.locator('button[type=submit]').click();
  await page.locator('#bulk-said p').first().waitFor();
  await quiet(page);
  const labelled = (await stored()).filter((issue) => same(issue.labels, ['dinero', 'web'])).map((issue) => issue.key).sort();
  check(same(labelled, ['PC-1', 'PC-3']), `the server changed both: ${labelled}`);
  await page.screenshot({ path: `${OUT}/search-bulk.png`, fullPage: true });

  // The file downloaded: the query, its mark, its separator, no formula.
  const download = async () => {
    await button('Exportar').click();
    const [file] = await Promise.all([page.waitForEvent('download'), inside('Descargar').click()]);
    return { name: file.suggestedFilename(), path: await file.path() };
  };
  await button('Exportar').click();
  check(await dialog.locator('input[type=radio]').nth(1).isChecked(), 'in Spanish it offers the semicolon');
  await page.screenshot({ path: `${OUT}/search-export.png`, fullPage: true });
  await page.keyboard.press('Escape');
  let file = await download();
  let lines = readFileSync(file.path, 'utf8').trimEnd().split('\r\n');
  check(file.name === 'PC.csv' && lines[0].startsWith('\ufeffClave;Tipo;Título;'), `${file.name}: ${lines[0]}`);
  check(lines.length === 3, `only the query: ${lines.length - 1} issues`);
  await search('');
  file = await download();
  lines = readFileSync(file.path, 'utf8').trimEnd().split('\r\n');
  check(lines.some((line) => line.startsWith('PC-2;Error;"\'=1+1; cobro duplicado";')), 'the formula has its mark');
  check(await dialog.count() === 0, 'and the dialog closed');

  // A file of Jira: looked at, then imported, with a status to create.
  const jira = [
    'Summary,Issue Type,Issue key,Status,Status Category,Assignee,Sprint,Parent,Watchers',
    'Mapa,Epic,JI-1,Por hacer,To Do,,,,',
    '<img src=x onerror=alert(1)>,Story,JI-2,Revisión,In Progress,LUCIA.M,,JI-1,',
    'Ruta,Task,JI-3,Hecho,Done,<b>nadie</b>,Sprint 9,,',
    ',Task,JI-4,,,,,,',
  ].join('\n');
  await button('Importar').click();
  const input = dialog.locator('#import-file');
  check(await focused() === 'import-file', `the focus is on the file: ${await focused()}`);
  await input.setInputFiles({ name: 'grande.csv', mimeType: 'text/csv', buffer: Buffer.alloc(5 * 1024 * 1024 + 1, 'a') });
  await dialog.getByText('El archivo pasa de 5 MB.').waitFor();
  await input.setInputFiles({ name: 'vacio.csv', mimeType: 'text/csv', buffer: Buffer.from('') });
  await dialog.getByText('El archivo está vacío.').waitFor();
  await inside('Elegir otro archivo').click();
  await input.setInputFiles({ name: '<i>jira</i>.csv', mimeType: 'text/csv', buffer: Buffer.from(jira) });
  await dialog.getByText('Tareas que se crearán: 3 de 4 filas.').waitFor();
  await page.waitForTimeout(100);
  check(await focused() === 'import-said', `the focus is on what it says: ${await focused()}`);
  let said = await dialog.innerText();
  for (const words of ['<i>jira</i>.csv', 'Watchers', '<b>nadie</b>', 'Sprint 9', 'Revisión', 'Fila 5: Falta el título.']) {
    check(said.includes(words), `it says «${words}»`);
  }
  await dialog.getByRole('checkbox', { name: 'Crear los estados que faltan' }).click();
  await quiet(page);
  await page.screenshot({ path: `${OUT}/search-import.png`, fullPage: true });
  await inside('Crear 3 tareas').click();
  await dialog.getByText('Se crearon 3 tareas.').waitFor();
  await quiet(page);
  check(await focused() === 'import-result', `the focus is on the result: ${await focused()}`);
  await page.screenshot({ path: `${OUT}/search-imported.png`, fullPage: true });
  await inside('Cerrar').last().click();
  check((await keys()).length === 7, `the list shows them: ${await keys()}`);
  check(await page.locator('.list-table img').count() === 0, 'a title is drawn as text');
  const now = await stored();
  const [epic, story] = ['Mapa', '<img src=x onerror=alert(1)>'].map((title) => now.find((issue) => issue.title === title));
  check(story.parent_id === epic.issue_id && story.assignee_id, 'the parent and the assignee came from the file');
  const statuses = (await call('GET', `${base}/workflow`)).body.statuses.map((status) => status.name);
  check(statuses.includes('Revisión'), `the status was created: ${statuses}`);

  // What is exported comes back as copies.
  file = await download();
  await button('Importar').click();
  await input.setInputFiles(file.path);
  await inside('Crear 7 tareas').click();
  await dialog.getByText('Se crearon 7 tareas.').waitFor();
  await inside('Cerrar').last().click();
  await quiet(page);
  check((await stored()).filter((issue) => issue.title === '=1+1; cobro duplicado').length === 2, 'the title came back as it was');

  // Deleting what was chosen.
  await search('clave = PC-8');
  await row('PC-8').click();
  await page.locator('.bulk-bar').getByRole('button', { name: 'Eliminar' }).click();
  await inside('Sí, eliminar').click();
  await page.locator('#bulk-said p').first().waitFor();
  check(!(await stored()).some((issue) => issue.key === 'PC-8'), 'the server deleted it');

  // On a phone: no sideways scroll of the page, and the dialogs fit.
  const phone = await browser.newContext({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, locale: 'en-US' });
  await phone.request.post(`${BASE}/api/v1/sessions`, { data: account });
  const small = await phone.newPage();
  watch(small);
  await small.goto(`${BASE}/projects/${project}`);
  await small.getByRole('link', { name: 'List', exact: true }).click();
  await small.waitForSelector('.list-table tbody tr');
  await quiet(small);
  const wide = () => small.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
  const fits = async (what) => {
    const box = await small.getByRole('dialog').boundingBox();
    check(box && box.x >= 0 && box.x + box.width <= 390 && !await wide(), `phone: ${what} fits the screen`);
  };
  check(!await wide(), 'phone: the page does not scroll sideways');
  await small.screenshot({ path: `${OUT}/search-phone.png`, fullPage: true });
  await small.getByRole('button', { name: 'Export', exact: true }).click();
  check(await small.locator('input[type=radio]').first().isChecked(), 'in English it offers the comma');
  await fits('exporting');
  await small.getByRole('dialog').getByRole('button', { name: 'Cancel' }).click();
  await small.getByRole('button', { name: 'Import', exact: true }).click();
  await small.locator('#import-file').setInputFiles({ name: `${'largo'.repeat(30)}.csv`, mimeType: 'text/csv', buffer: Buffer.from(jira.replace('Watchers', 'W'.repeat(300))) });
  await small.getByText('Issues that will be created: 3 of 4 rows.').waitFor();
  await fits('importing');
  await small.screenshot({ path: `${OUT}/search-phone-import.png` });

  check(errors.length === 0, `no page errors (${errors.join(' | ')})`);
  await browser.close();
  if (failures.length) {
    console.log(`\n${failures.length} failed`);
    process.exit(1);
  }
  console.log('\nall passed');
})().catch((error) => { console.error(error); process.exit(1); });
