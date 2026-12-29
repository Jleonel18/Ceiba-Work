// Browser smoke test of the timeline of a project (E7-3, D77), on the
// mounted page against the real server, at the width of a computer
// (1280 × 800) and of a phone (390 × 844).
//
// It checks what the scenarios of `ceiba-ui` cannot: that the tab
// «Cronograma» follows «Sprints», that the bars are drawn where their days
// are, over the line of today; that the mouse moves a bar, stretches it by
// its end and draws one on an empty row, and the server keeps the days;
// that Escape puts a bar back and a plain click opens the panel; that the
// arrows move the bar in focus and Enter saves, with the focus kept; that
// the names and the scale stay while the days scroll; the three zooms; and
// on the phone, that the page never scrolls sideways, that a real finger
// (CDP touch input) that holds a bar drags it, and that a quick swipe
// scrolls the days instead.
//
// Needs a server on a new, empty database, serving the built interface:
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
//   node apps/web/smoke/timeline.js <folder for the screenshots>
//
// It founds the organization itself, so it runs once per database.
//
// The stories it walks, read by `apps/web/tests/mvp_traceability.rs` (D58):
// Covers: E7-3
const { chromium } = require('playwright');
const { until } = require('./until');

const BASE = process.env.CEIBA_SMOKE_BASE || 'http://127.0.0.1:8080';
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

// Today, for the browser: the bars are drawn against it.
const TODAY = new Date('2026-12-23T12:00:00Z');
// A day in the view by months, in pixels.
const DAY = 8;

const row = (page, key) => page.locator('.tl-row', { has: page.locator(`.key:text-is("${key}")`) });
const bar = (page, key) => row(page, key).locator('.tl-bar');
const keysOf = (page) => page.locator('.tl-row .key').allInnerTexts();
const middle = async (locator) => { const b = await locator.boundingBox(); return { x: b.x + b.width / 2, y: b.y + b.height / 2, ...{ left: b.x, right: b.x + b.width, width: b.width } }; };

async function quiet(page) {
  await page.waitForLoadState('networkidle');
  await page.waitForTimeout(200);
}

async function settled(page) {
  await until(page, () => !document.querySelector('.tl-bar.waiting') && !document.querySelector('.tl.dragging'));
  await quiet(page);
}

async function drag(page, from, dx, { release = true } = {}) {
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(from.x + Math.sign(dx) * 6, from.y, { steps: 2 });
  await page.mouse.move(from.x + dx, from.y, { steps: 8 });
  if (release) await page.mouse.up();
}

// A real finger, through the browser's own touch input (CDP): it rests
// `hold` milliseconds and moves `dx`.
async function touchDrag(page, from, dx, hold) {
  const cdp = await page.context().newCDPSession(page);
  const touch = (type, points) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: points });
  await touch('touchStart', [{ x: from.x, y: from.y, id: 1 }]);
  await page.waitForTimeout(hold);
  for (let i = 1; i <= 8; i += 1) await touch('touchMove', [{ x: from.x + (dx * i) / 8, y: from.y, id: 1 }]);
  const lifted = await page.locator('.tl-bar.drafted').count();
  await touch('touchEnd', []);
  await cdp.detach();
  await page.waitForTimeout(300);
  return lifted;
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

  // An epic with three children, one done, one of them with a subtask; an
  // issue with dates, one in a planned sprint and an epic without anything.
  const issues = {};
  const create = async (type, title, parent) => {
    const made = await call('POST', `${base}/issues`, { type, title, parent_id: parent && issues[parent].issue_id });
    check(made.status === 201, `create «${title}» (${made.status})`);
    issues[made.body.key] = made.body;
  };
  await create('epic', 'Acceso de clientes');
  await create('story', 'Entrar con contraseña', 'PC-1');
  await create('story', 'Recuperar la cuenta', 'PC-1');
  await create('subtask', 'Formulario del código', 'PC-3');
  await create('task', 'Publicar la aplicación');
  await create('epic', 'Pagos en línea');
  await create('task', 'Revisar los textos de ayuda');
  const edit = async (key, fields) => {
    const issue = issues[key];
    const saved = await call('PUT', `${base}/issues/${issue.issue_id}`, {
      revision: issue.revision, title: issue.title, parent_id: issue.parent_id, ...fields,
    });
    check(saved.status === 200, `edit ${key} (${saved.status})`);
    issues[key] = saved.body;
  };
  const stored = async (key) => {
    const all = await call('GET', `${base}/issues`);
    const issue = (all.body.issues || all.body).find((one) => one.key === key);
    return [issue.start_date, issue.due_date];
  };
  await edit('PC-2', { start_date: '2026-12-01', due_date: '2026-12-10' });
  await edit('PC-3', { start_date: '2026-12-08', due_date: '2026-12-21' });
  await edit('PC-5', { start_date: '2026-12-28', due_date: '2027-01-08', priority: 'high' });
  a = await call('POST', `${base}/sprints`, { name: 'PC Sprint 1', start_date: '2026-12-14', end_date: '2026-12-25' });
  check(a.status === 201, `create «PC Sprint 1» (${a.status})`);
  const first = a.body;
  a = await call('POST', `${base}/sprints`, { name: 'PC Sprint 2', start_date: '2027-01-04', end_date: '2027-01-15' });
  check(a.status === 201, `create «PC Sprint 2» (${a.status})`);
  const second = a.body;
  a = await call('POST', `${base}/sprints/${first.sprint_id}/start`, { revision: 1 });
  check(a.status === 200, `start «PC Sprint 1» (${a.status})`);
  await edit('PC-7', { sprint_id: second.sprint_id });
  for (const [key, to] of [['PC-2', 'Hecho'], ['PC-3', 'En curso']]) {
    a = await call('PUT', `${base}/issues/${issues[key].issue_id}/status`, { from: statusId('Por hacer'), to: statusId(to) });
    check(a.status === 200, `move ${key} to «${to}» (${a.status})`);
  }

  await context.clock.setFixedTime(TODAY);
  const page = await context.newPage();
  const errors = [];
  const watch = (target) => {
    target.on('pageerror', (e) => errors.push(e.message));
    // Anything the Content-Security-Policy refused (D61).
    target.on('console', (m) => { if (/Content Security Policy/.test(m.text()) || (m.type() === 'warning' && /reactive/i.test(m.text()))) errors.push(m.text()); });
  };
  watch(page);
  const edits = [];
  page.on('request', (q) => { if (q.method() === 'PUT' && /\/issues\/[^/]+$/.test(q.url())) edits.push(JSON.parse(q.postData() || '{}')); });

  await page.goto(`${BASE}/projects/${project}`);
  await page.waitForSelector('.kcol[data-status]', { timeout: 15000 });
  const tabs = await page.locator('.ptabs a').allInnerTexts();
  check(same(tabs, ['Tablero', 'Backlog', 'Lista', 'Sprints', 'Versiones', 'Cronograma', 'Informes', 'Actividad', 'Miembros']), `the tabs: ${tabs}`);
  await page.getByRole('link', { name: 'Cronograma' }).click();
  await page.waitForSelector('.tl-row', { timeout: 15000 });
  await quiet(page);
  check(page.url().endsWith(`/projects/${project}/timeline`), 'the address is /projects/{id}/timeline');

  // What it shows.
  check(same(await keysOf(page), ['PC-1', 'PC-2', 'PC-3', 'PC-6', 'PC-5', 'PC-7']), `the rows: ${await keysOf(page)}`);
  check((await row(page, 'PC-1').locator('.tl-progress > span').first().innerText()) === '1/2', 'the epic says 1/2');
  const now = await page.locator('.tl-lines i.now').boundingBox();
  const publish = await bar(page, 'PC-5').boundingBox();
  // From the middle of the 23rd to the start of the 28th.
  check(Math.abs(publish.x - now.x - 4.5 * DAY) <= 1.5, `PC-5 starts four days and a half after today (${publish.x - now.x}px)`);
  check(Math.abs(publish.width - 12 * DAY) <= 1, `PC-5 takes 12 days (${publish.width}px)`);
  check(await page.locator('.tl-bar.inferred').count() === 2, 'the bars of PC-1 and PC-7 are drawn as inferred');
  check(await bar(page, 'PC-6').count() === 0, 'PC-6 has no bar');
  check((await row(page, 'PC-3').locator('.tl-beside').innerText()) === 'vencida', 'PC-3 is overdue');
  check((await page.locator('.tl-sprint').count()) === 2, 'the two sprints are above');
  await page.screenshot({ path: `${OUT}/timeline.png`, fullPage: true });

  // The mouse moves PC-5 a week later; nothing else of it changes.
  await drag(page, await middle(bar(page, 'PC-5')), 7 * DAY, { release: false });
  check((await row(page, 'PC-5').locator('.tl-beside.days').innerText()).includes('4 ene 2027'), 'the days are said while it moves');
  await page.screenshot({ path: `${OUT}/timeline-dragging.png`, fullPage: true });
  await page.mouse.up();
  await settled(page);
  check(same(await stored('PC-5'), ['2027-01-04', '2027-01-15']), `PC-5 moved a week (${await stored('PC-5')})`);
  check(edits.length === 1 && edits[0].priority === 'high', 'one edit was sent, with the rest as it was');
  check(await page.locator('dialog.issue-panel').count() === 0, 'dropping it opens no panel');

  // Its end, three days earlier.
  let at = await middle(bar(page, 'PC-5'));
  await drag(page, { x: at.right - 3, y: at.y }, -3 * DAY);
  await settled(page);
  check(same(await stored('PC-5'), ['2027-01-04', '2027-01-12']), `PC-5 ends earlier (${await stored('PC-5')})`);
  at = await middle(bar(page, 'PC-5'));
  await drag(page, { x: at.left + 3, y: at.y }, -2 * DAY);
  await settled(page);
  check(same(await stored('PC-5'), ['2027-01-02', '2027-01-12']), `PC-5 starts earlier (${await stored('PC-5')})`);

  // Escape puts it back, and a click opens the panel.
  const before = edits.length;
  await drag(page, await middle(bar(page, 'PC-5')), 40, { release: false });
  await page.keyboard.press('Escape');
  await page.mouse.up();
  await quiet(page);
  check(edits.length === before && await page.locator('.tl-bar.drafted').count() === 0, 'Escape puts the bar back and sends nothing');
  await bar(page, 'PC-5').click();
  await page.waitForSelector('dialog.issue-panel');
  check((await page.locator('dialog.issue-panel').innerText()).includes('Publicar la aplicación'), 'a click opens the panel');
  await page.keyboard.press('Escape');
  await page.waitForSelector('dialog.issue-panel', { state: 'detached' });

  // Drawing a bar on a row without dates.
  const line = await row(page, 'PC-6').locator('.tl-track').boundingBox();
  const nowX = (await page.locator('.tl-lines i.now').boundingBox()).x + 1;
  await drag(page, { x: nowX, y: line.y + line.height / 2 }, 4 * DAY);
  await settled(page);
  check(same(await stored('PC-6'), ['2026-12-23', '2026-12-27']), `PC-6 is drawn from today (${await stored('PC-6')})`);

  // The keyboard: two days later, one more at the end, and Enter.
  await bar(page, 'PC-6').focus();
  for (const key of ['ArrowRight', 'ArrowRight', 'Shift+ArrowRight']) await page.keyboard.press(key);
  const quietly = edits.length;
  await page.keyboard.press('Enter');
  await settled(page);
  check(edits.length === quietly + 1, 'the keyboard sends one edit, with Enter');
  check(same(await stored('PC-6'), ['2026-12-25', '2026-12-30']), `PC-6 moved with the keyboard (${await stored('PC-6')})`);
  check(await bar(page, 'PC-6').evaluate((el) => el === document.activeElement), 'its bar keeps the focus');
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('Escape');
  await quiet(page);
  check(edits.length === quietly + 1 && await page.locator('.tl-bar.drafted').count() === 0, 'Escape puts back what the keyboard moved');

  // The names and the scale stay in sight.
  const side = await row(page, 'PC-5').locator('.tl-side').boundingBox();
  await page.locator('.tl').evaluate((el) => { el.scrollLeft += 300; });
  await quiet(page);
  check((await row(page, 'PC-5').locator('.tl-side').boundingBox()).x === side.x, 'the names stay while the days scroll');
  await page.getByRole('button', { name: 'Hoy' }).click();
  await quiet(page);

  // Rows open and close; what is done can be hidden.
  await row(page, 'PC-3').locator('.tl-toggle').click();
  check((await keysOf(page)).includes('PC-4'), 'PC-3 opens and shows its subtask');
  await page.getByRole('button', { name: 'Ocultar lo terminado' }).click();
  check(!(await keysOf(page)).includes('PC-2'), 'what is done is hidden');
  await page.getByRole('button', { name: 'Ocultar lo terminado' }).click();
  for (const [name, file] of [['Semanas', 'weeks'], ['Trimestres', 'quarters']]) {
    await page.getByRole('button', { name }).click();
    await page.getByRole('button', { name: 'Hoy' }).click();
    await quiet(page);
    const line2 = await page.locator('.tl-lines i.now').boundingBox();
    check(line2.x > side.x + side.width && line2.x < 1280, `by ${file}, today is in sight`);
    await page.screenshot({ path: `${OUT}/timeline-${file}.png`, fullPage: true });
  }
  await page.getByRole('button', { name: 'Meses' }).click();

  // Someone changed it meanwhile: the bar goes back and it is said.
  const seen = (await call('GET', `${base}/issues`)).body;
  const latest = (seen.issues || seen).find((one) => one.key === 'PC-6');
  issues['PC-6'] = latest;
  await edit('PC-6', { title: 'Pagos con tarjeta', start_date: latest.start_date, due_date: latest.due_date });
  await page.getByRole('button', { name: 'Hoy' }).click();
  await quiet(page);
  await drag(page, await middle(bar(page, 'PC-6')), 5 * DAY);
  await settled(page);
  check((await page.locator('.status').innerText()).includes('Esa tarea cambió mientras tanto.'), 'a change in between is said');
  check((await row(page, 'PC-6').innerText()).includes('Pagos con tarjeta'), 'and the row shows what it has now');
  check(same(await stored('PC-6'), ['2026-12-25', '2026-12-30']), 'its days did not change');

  // On a phone.
  const phone = await browser.newContext({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, locale: 'es-ES' });
  await phone.request.post(`${BASE}/api/v1/sessions`, { data: { username: 'lucia.m', password: 'Clave-segura-1' } });
  await phone.clock.setFixedTime(TODAY);
  const small = await phone.newPage();
  watch(small);
  await small.goto(`${BASE}/projects/${project}/timeline`);
  await small.waitForSelector('.tl-row', { timeout: 15000 });
  await quiet(small);
  check(!(await small.evaluate(() => document.documentElement.scrollWidth > window.innerWidth)), 'phone: the page does not scroll sideways');
  await bar(small, 'PC-6').scrollIntoViewIfNeeded();
  await small.screenshot({ path: `${OUT}/timeline-phone.png`, fullPage: true });
  let lifted = await touchDrag(small, await middle(bar(small, 'PC-6')), -60, 30);
  check(lifted === 0 && same(await stored('PC-6'), ['2026-12-25', '2026-12-30']), 'phone: a quick swipe moves no bar');
  await quiet(small);
  await bar(small, 'PC-6').scrollIntoViewIfNeeded();
  lifted = await touchDrag(small, await middle(bar(small, 'PC-6')), 3 * DAY, 400);
  await settled(small);
  check(lifted === 1 && same(await stored('PC-6'), ['2026-12-28', '2027-01-02']), `phone: holding a bar moves it (${await stored('PC-6')})`);

  check(errors.length === 0, `no page errors (${errors.join(' | ')})`);
  await browser.close();
  if (failures.length) {
    console.log(`\n${failures.length} failed`);
    process.exit(1);
  }
  console.log('\nall passed');
})();
