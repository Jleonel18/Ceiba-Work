// Browser smoke test of the two kinds of board (E5-3, D100), on the mounted
// page, at the width of a computer (1280 × 800) and of a phone (390 × 844).
//
// Against the real server: with an active sprint the dialog of the board
// refuses and names it; once closed, the board switches to continuous and
// the «Sprints» tab, the choice of sprint and the sprint of each card are
// gone, and editing an issue keeps its sprint. Two issues of different
// sprints are ordered in the single list of the backlog (the request says
// the sprint of the neighbour, `neighbour_sprint`) and stay so after a
// reload. Back to sprints, the planned sprint has its issues. A project from
// the Kanban template starts continuous. The controls are at least 44 px
// high on the phone, and the page never scrolls sideways.
//
// Needs a server on a new, empty database, serving the built interface:
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
//   node apps/web/smoke/board-mode.js <folder for the screenshots>
//
// It founds the organization itself, so it runs once per database.
//
// The stories it walks, read by `apps/web/tests/mvp_traceability.rs` (D58):
// Covers: E5-3
const { chromium } = require('playwright');
const { until } = require('./until');

const BASE = 'http://127.0.0.1:8080';
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

const cardOf = (page, key) => page.locator(`.card[aria-label^="${key} "]`);
const row = (page, key) => page.locator(`.backlog-row:has(.backlog-open[aria-label^="${key} "])`);
const tabs = (page) => page.locator('.ptabs a').allInnerTexts();
const line = (page) => page.locator('.board-tools .mode').innerText();
const sections = (page) => page.locator('.backlog-section h2').allInnerTexts();
const keys = (page) => page.locator('.backlog-row .key').allInnerTexts();

async function quiet(page) {
  await until(page, () => !document.querySelector('.card.waiting') && !document.querySelector('.backlog-row.waiting'));
  await page.waitForLoadState('networkidle');
}

async function noPageScroll(page, tag, where) {
  const wide = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
  check(!wide, `${tag}: the page does not scroll sideways ${where}`);
}

// What is meant for a finger is at least 44 px high.
async function checkTargets(page, tag, selector, where) {
  const small = await page.$$eval(selector, (controls) => controls
    .map((el) => ({ what: el.id || el.className || el.textContent.trim(), height: el.getBoundingClientRect().height }))
    .filter(({ height }) => height < 43.5)
    .map(({ what, height }) => `${what} ${Math.round(height)}`));
  check(small.length === 0, `${tag}: ${where} at least 44 px high (${small.join(', ')})`);
}

(async () => {
  const browser = await chromium.launch();

  // The organization and two projects per width, through the API.
  const api = await browser.newContext();
  let r = await api.request.post(`${BASE}/api/v1/organizations`, { data: {
    organization_name: 'Taller Norte', username: 'lucia.m', email: 'lucia@example.com', password: 'Clave-segura-1',
  } });
  check(r.status() === 201, `found the organization (${r.status()})`);
  const org = (await r.json()).organization_id;

  for (const [tag, options] of [
    ['computer', { viewport: { width: 1280, height: 800 }, locale: 'es-ES' }],
    ['phone', { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, locale: 'es-ES' }],
  ]) {
    const context = await browser.newContext(options);
    const call = async (method, path, data) => {
      const response = await context.request.fetch(`${BASE}/api/v1${path}`, { method, data });
      const body = response.headers()['content-type']?.includes('json') ? await response.json() : null;
      return { status: response.status(), body };
    };
    r = await context.request.post(`${BASE}/api/v1/sessions`, { data: { username: 'lucia.m', password: 'Clave-segura-1' } });
    check(r.status() === 201 || r.status() === 200, `${tag}: sign in (${r.status()})`);
    const key = tag === 'computer' ? 'PC' : 'MOV';
    let a = await call('POST', `/organizations/${org}/projects`, { name: `Portal ${tag}`, key, template: 'scrum', language: 'es' });
    check(a.status === 201, `${tag}: create the project (${a.status})`);
    const project = a.body.project_id;
    const base = `/organizations/${org}/projects/${project}`;
    for (let i = 0; i < 50; i += 1) {
      a = await call('GET', `${base}/workflow`);
      if (a.status === 200) break;
      await new Promise((done) => setTimeout(done, 200));
    }

    // Four tasks: the first in the active sprint, the second in the planned
    // one, the others in none.
    const [one, two, three, four] = [1, 2, 3, 4].map((n) => `${key}-${n}`);
    const issues = {};
    for (const title of ['Publicar la aplicación', 'Revisar textos', 'Preparar la demo', 'Medir el tiempo de carga']) {
      a = await call('POST', `${base}/issues`, { type: 'task', title });
      check(a.status === 201, `${tag}: create «${title}» (${a.status})`);
      issues[a.body.key] = a.body;
    }
    const sprints = {};
    for (const [name, start, end] of [['Sprint 1', '2026-12-01', '2026-12-14'], ['Sprint 2', '2027-03-01', '2027-03-12']]) {
      a = await call('POST', `${base}/sprints`, { name, start_date: start, end_date: end });
      check(a.status === 201, `${tag}: create «${name}» (${a.status})`);
      sprints[name] = a.body.sprint_id;
    }
    a = await call('POST', `${base}/sprints/${sprints['Sprint 1']}/start`, { revision: 1 });
    check(a.status === 200, `${tag}: start «Sprint 1» (${a.status})`);
    for (const [issue, sprint] of [[one, 'Sprint 1'], [two, 'Sprint 2']]) {
      a = await call('PUT', `${base}/issues/${issues[issue].issue_id}`, { revision: 1, title: issues[issue].title, sprint_id: sprints[sprint] });
      check(a.status === 200, `${tag}: plan ${issue} in «${sprint}» (${a.status})`);
    }
    const stored = async (issue) => (await call('GET', `${base}/issues`)).body.issues.find((i) => i.key === issue);

    const page = await context.newPage();
    const errors = [];
    page.on('pageerror', (e) => errors.push(e.message));
    // Anything the Content-Security-Policy refused (D61).
    page.on('console', (m) => { if (/Content Security Policy/.test(m.text())) errors.push(m.text()); });
    const ranks = [];
    page.on('request', (q) => { if (q.method() === 'PUT' && q.url().endsWith('/rank')) ranks.push(q.postDataJSON()); });

    // With an active sprint the dialog names it and offers no confirmation.
    await page.goto(`${BASE}/projects/${project}`);
    await page.waitForSelector('#board-mode', { timeout: 15000 });
    await quiet(page);
    check((await line(page)).startsWith('Tablero por sprints'), `${tag}: the line says it is by sprints`);
    if (tag === 'phone') await checkTargets(page, tag, '#board-mode', '«Cambiar» is');
    await page.locator('#board-mode').click();
    await page.waitForSelector('dialog[open] .mode-blocking');
    check(same(await page.locator('.mode-blocking li').allInnerTexts(), ['Sprint 1']), `${tag}: the dialog names the active sprint`);
    check(await page.locator('dialog[open] button[type=submit]').count() === 0, `${tag}: it offers no confirmation`);
    if (tag === 'phone') await checkTargets(page, tag, 'dialog[open] button, dialog[open] a.btn', 'the controls of the refusal are');
    await noPageScroll(page, tag, 'with the refusal open');
    await page.screenshot({ path: `${OUT}/${tag}-board-mode-blocked.png` });
    await page.keyboard.press('Escape');
    await page.waitForSelector('dialog[open]', { state: 'detached' });
    check(await page.evaluate(() => document.activeElement?.id) === 'board-mode', `${tag}: Escape gives the focus back to «Cambiar»`);

    // Close the sprint from its tab, reached through the dialog.
    await page.locator('#board-mode').click();
    await page.locator('#mode-sprints').click();
    await page.waitForSelector('.sprint-card');
    await page.locator('.sprint-card', { hasText: 'Sprint 1' }).getByRole('button', { name: 'Cerrar' }).click();
    await page.getByRole('dialog').getByRole('button', { name: 'Cerrar sprint' }).click();
    await quiet(page);
    // Its issues move through the delivery of the server.
    for (let i = 0; i < 30 && (await stored(one)).sprint_id !== null; i += 1) await page.waitForTimeout(200);
    check((await stored(one)).sprint_id === null, `${tag}: ${one} went back to the backlog`);

    // Switch to continuous.
    await page.goto(`${BASE}/projects/${project}`);
    await page.waitForSelector('.card');
    await quiet(page);
    check(await cardOf(page, two).locator('.card-sprint').innerText() === 'Sprint 2', `${tag}: a card says its sprint`);
    await page.locator('#board-mode').click();
    await page.waitForSelector('dialog[open] button[type=submit]');
    check((await page.innerText('dialog[open]')).includes('Pasar a un tablero continuo'), `${tag}: the dialog says what it does`);
    await page.screenshot({ path: `${OUT}/${tag}-board-mode-switch.png` });
    await page.locator('dialog[open] button[type=submit]').click();
    await page.waitForSelector('dialog[open]', { state: 'detached' });
    await quiet(page);
    check((await line(page)).startsWith('Tablero continuo'), `${tag}: the line says it is continuous`);
    check(!(await tabs(page)).includes('Sprints'), `${tag}: the «Sprints» tab is gone (${await tabs(page)})`);
    check(await page.locator('.board-scope').count() === 0, `${tag}: there is no choice of sprint`);
    check(await page.locator('.card-sprint').count() === 0, `${tag}: no card says a sprint`);
    check(await page.locator('.card').count() === 4, `${tag}: the four issues are together`);
    await noPageScroll(page, tag, 'on the continuous board');
    await page.screenshot({ path: `${OUT}/${tag}-board-mode-continuous.png`, fullPage: true });

    // Editing keeps the sprint the issue had.
    await cardOf(page, two).click();
    await page.getByRole('button', { name: 'Editar', exact: true }).click();
    await page.waitForSelector('#edit-title');
    check(await page.locator('#edit-sprint').count() === 0, `${tag}: the form offers no sprint`);
    await page.getByRole('dialog').getByRole('button', { name: 'Guardar', exact: true }).click();
    await page.waitForSelector('#edit-title', { state: 'detached' });
    await quiet(page);
    check((await stored(two)).sprint_id === sprints['Sprint 2'], `${tag}: ${two} keeps its sprint after an edit`);
    await page.keyboard.press('Escape');
    await page.waitForSelector('dialog[open]', { state: 'detached' });

    // One list in the backlog, and an order between sprints.
    await page.goto(`${BASE}/projects/${project}/backlog`);
    await page.waitForSelector('.backlog-row');
    await quiet(page);
    check(same(await sections(page), ['Backlog']), `${tag}: the backlog is one section (${await sections(page)})`);
    check(same(await keys(page), [one, two, three, four]), `${tag}: with every issue (${await keys(page)})`);
    const up = async (issue) => {
      const sent = ranks.length;
      await row(page, issue).getByRole('button', { name: new RegExp(`^Subir ${issue} `) }).click();
      await quiet(page);
      return ranks.length === sent + 1 ? ranks[sent] : {};
    };
    let sent = await up(three);
    check(sent.before === issues[two].issue_id && sent.neighbour_sprint === sprints['Sprint 2'],
      `${tag}: the order says the sprint of the neighbour (${JSON.stringify(sent)})`);
    await page.reload();
    await page.waitForSelector('.backlog-row');
    await quiet(page);
    check(same(await keys(page), [one, three, two, four]), `${tag}: the order survives a reload (${await keys(page)})`);
    sent = await up(two);
    check(sent.before === issues[three].issue_id && sent.neighbour_sprint === null,
      `${tag}: a neighbour in no sprint is said as none (${JSON.stringify(sent)})`);
    await page.reload();
    await page.waitForSelector('.backlog-row');
    await quiet(page);
    check(same(await keys(page), [one, two, three, four]), `${tag}: and survives a reload (${await keys(page)})`);
    check((await stored(two)).sprint_id === sprints['Sprint 2'], `${tag}: ordering keeps the sprint`);
    await noPageScroll(page, tag, 'on the backlog');
    await page.screenshot({ path: `${OUT}/${tag}-board-mode-backlog.png`, fullPage: true });

    // Another tab, opened directly, and the address of the sprints.
    await page.goto(`${BASE}/projects/${project}/members`);
    await page.waitForSelector('.ptabs a');
    await page.waitForLoadState('networkidle');
    check(!(await tabs(page)).includes('Sprints'), `${tag}: opened by «Miembros», no «Sprints» tab`);
    await page.goto(`${BASE}/projects/${project}/sprints`);
    await page.getByRole('link', { name: 'Ir al tablero' }).waitFor();
    check(await page.locator('.sprint-card').count() === 0, `${tag}: the address of the sprints lists none`);
    await noPageScroll(page, tag, 'on the sprints of a continuous board');
    await page.screenshot({ path: `${OUT}/${tag}-board-mode-sprints.png` });
    await page.getByRole('link', { name: 'Ir al tablero' }).click();

    // Back to sprints: the planned one is there with its issue.
    await page.locator('#board-mode').click();
    await page.locator('dialog[open] button[type=submit]').click();
    await page.waitForSelector('dialog[open]', { state: 'detached' });
    await quiet(page);
    check((await line(page)).startsWith('Tablero por sprints'), `${tag}: back to sprints`);
    check((await tabs(page)).includes('Sprints'), `${tag}: the «Sprints» tab is back`);
    await page.goto(`${BASE}/projects/${project}/backlog`);
    await page.waitForSelector('.backlog-row');
    await quiet(page);
    const planned = page.locator('.backlog-section', { has: page.locator('h2:text-is("Sprint 2")') });
    check(same(await planned.locator('.key').allInnerTexts(), [two]), `${tag}: the planned sprint has its issue`);
    await page.screenshot({ path: `${OUT}/${tag}-board-mode-back.png`, fullPage: true });

    // A project from the Kanban template starts continuous.
    a = await call('POST', `/organizations/${org}/projects`, { name: `Flujo ${tag}`, key: `${key}K`, template: 'kanban', language: 'es' });
    check(a.status === 201, `${tag}: create the Kanban project (${a.status})`);
    await page.goto(`${BASE}/projects/${a.body.project_id}`);
    await page.waitForSelector('#board-mode', { timeout: 15000 });
    await quiet(page);
    check((await line(page)).startsWith('Tablero continuo'), `${tag}: the Kanban template starts continuous`);
    check(!(await tabs(page)).includes('Sprints'), `${tag}: without the «Sprints» tab`);
    await page.screenshot({ path: `${OUT}/${tag}-board-mode-kanban.png`, fullPage: true });

    check(errors.length === 0, `${tag}: no errors on the page (${errors.join('; ')})`);
    await context.close();
  }

  await browser.close();
  console.log(failures.length ? `${failures.length} failed` : 'all passed');
  process.exit(failures.length ? 1 : 0);
})().catch((error) => { console.error(error); process.exit(1); });
