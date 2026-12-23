// Browser smoke test of what blocks each issue (E4-9, D78), on the mounted
// page against the real server, at the width of a computer (1280 × 800)
// and of a phone (390 × 844).
//
// It checks what the scenarios of `ceiba-ui` cannot: that the edit form
// adds and removes the issues that block another and the server keeps them;
// that the card, the panel and the history say it; that its links open the
// other issue; and that the timeline draws the arrows between the bars,
// from the end of one to the start of the other, follows a bar being
// moved, and says when one starts before the end of what blocks it.
//
// Needs a server on a new, empty database, serving the built interface:
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
//   node apps/web/smoke/dependencies.js <folder for the screenshots>
//
// It founds the organization itself, so it runs once per database.
//
// The stories it walks, read by `apps/web/tests/mvp_traceability.rs` (D58):
// Covers: E4-9
const { chromium } = require('playwright');
const { until } = require('./until');

const BASE = process.env.CEIBA_SMOKE_BASE || 'http://127.0.0.1:8080';
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const TODAY = new Date('2026-12-23T12:00:00Z');

const row = (page, key) => page.locator('.tl-row', { has: page.locator(`.key:text-is("${key}")`) });
const bar = (page, key) => row(page, key).locator('.tl-bar');
const card = (page, key) => page.locator('.card', { has: page.locator(`.key:text-is("${key}")`) });
const quiet = async (page) => { await page.waitForLoadState('networkidle'); await page.waitForTimeout(200); };

// The tips of the arrows, in pixels of the page.
const tips = (page) => page.locator('.tl-links').evaluate((svg) => {
  const box = svg.getBoundingClientRect();
  const [, , width, height] = svg.getAttribute('viewBox').split(' ').map(Number);
  return [...svg.querySelectorAll('g')].map((g) => {
    const [x, y] = g.querySelector('polygon').getAttribute('points').split(' ')[0].split(',').map(Number);
    return { x: box.x + (x * box.width) / width, y: box.y + (y * box.height) / height, clash: g.classList.contains('clash') };
  });
});
const pointsAt = async (page, tip, key) => {
  const box = await bar(page, key).boundingBox();
  return Math.abs(tip.x - box.x) <= 1.5 && Math.abs(tip.y - (box.y + box.height / 2)) <= 2;
};

(async () => {
  const browser = await chromium.launch();
  const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, locale: 'es-ES' });
  const call = async (method, path, data) => {
    const response = await context.request.fetch(`${BASE}/api/v1${path}`, { method, data });
    const body = response.headers()['content-type']?.includes('json') ? await response.json() : null;
    return { status: response.status(), body };
  };
  let a = await call('POST', '/organizations', { organization_name: 'Taller Norte', username: 'lucia.m', email: 'lucia@example.com', password: 'Clave-segura-1' });
  check(a.status === 201, `found the organization (${a.status})`);
  const org = a.body.organization_id;
  a = await call('POST', '/sessions', { username: 'lucia.m', password: 'Clave-segura-1' });
  check(a.status === 200 || a.status === 201, `sign in (${a.status})`);
  a = await call('POST', `/organizations/${org}/projects`, { name: 'Portal de clientes', key: 'PC', template: 'scrum', language: 'es' });
  const project = a.body.project_id;
  const base = `/organizations/${org}/projects/${project}`;
  let workflow;
  for (let i = 0; i < 50 && !workflow; i += 1) {
    a = await call('GET', `${base}/workflow`);
    if (a.status === 200) workflow = a.body;
    else await new Promise((done) => setTimeout(done, 200));
  }
  const issues = {};
  for (const [title, start, due] of [
    ['Diseñar el pago', '2026-12-10', '2026-12-18'],
    ['Programar el pago', '2026-12-21', '2027-01-08'],
    ['Publicar el pago', '2027-01-04', '2027-01-15'],
  ]) {
    a = await call('POST', `${base}/issues`, { type: 'task', title });
    check(a.status === 201, `create «${title}» (${a.status})`);
    a = await call('PUT', `${base}/issues/${a.body.issue_id}`, { revision: 1, title, start_date: start, due_date: due });
    check(a.status === 200, `its dates (${a.status})`);
    issues[a.body.key] = a.body;
  }
  const blockers = async (key) => {
    const all = (await call('GET', `${base}/issues`)).body.issues;
    const ids = all.find((one) => one.key === key).blocked_by;
    return ids.map((id) => all.find((one) => one.issue_id === id).key).sort();
  };

  await context.clock.setFixedTime(TODAY);
  const errors = [];
  const watch = (target) => {
    target.on('pageerror', (e) => errors.push(e.message));
    target.on('console', (m) => { if (/Content Security Policy/.test(m.text()) || (m.type() === 'warning' && /reactive/i.test(m.text()))) errors.push(m.text()); });
  };
  const page = await context.newPage();
  watch(page);
  await page.goto(`${BASE}/projects/${project}`);
  await page.waitForSelector('.card', { timeout: 15000 });

  // Said in the edit form, one by one.
  await card(page, 'PC-3').click();
  await page.waitForSelector('dialog.issue-panel');
  const panel = page.locator('dialog.issue-panel');
  await panel.getByRole('button', { name: 'Editar' }).click();
  const add = page.locator('#edit-blocker');
  check(same(await add.locator('option').allInnerTexts(), ['Añadir una tarea…', 'PC-1 · Diseñar el pago', 'PC-2 · Programar el pago']), 'the form offers the other issues');
  await add.selectOption({ label: 'PC-1 · Diseñar el pago' });
  await add.selectOption({ label: 'PC-2 · Programar el pago' });
  check((await page.locator('.blockers li').count()) === 2, 'both are listed');
  check((await add.inputValue()) === '', 'the selector is ready for another one');
  await page.screenshot({ path: `${OUT}/dependencies-form.png` });
  await page.getByRole('button', { name: 'Quitar PC-1' }).click();
  check((await page.locator('.blockers li').count()) === 1, 'one is taken away');
  await panel.getByRole('button', { name: 'Guardar' }).click();
  await until(page, () => !document.querySelector('#edit-title'));
  await quiet(page);
  check(same(await blockers('PC-3'), ['PC-2']), `the server keeps it (${await blockers('PC-3')})`);
  check((await panel.locator('.facts').innerText()).includes('Programar el pago'), 'the panel says it');
  await panel.getByRole('tab', { name: 'Historial' }).click();
  await page.waitForSelector('.history-list');
  check((await page.locator('.history-list').innerText()).includes('bloqueada por: vacío → PC-2 · Programar el pago') || (await page.locator('.history-list').innerText()).includes('→ PC-2 · Programar el pago'), 'the history says it');
  await page.screenshot({ path: `${OUT}/dependencies-panel.png` });
  await panel.locator('.issue-link').click();
  await until(page, () => document.querySelector('#issue-panel-title')?.textContent.includes('PC-2'));
  check((await panel.locator('.facts').innerText()).includes('Publicar el pago'), 'its link opens the other, which says what it blocks');
  await page.keyboard.press('Escape');
  await page.waitForSelector('dialog.issue-panel', { state: 'detached' });
  check((await card(page, 'PC-3').innerText()).includes('Bloqueada por PC-2'), 'the card says it is blocked');
  await page.screenshot({ path: `${OUT}/dependencies-board.png` });

  // The timeline.
  a = await call('PUT', `${base}/issues/${issues['PC-2'].issue_id}`, {
    revision: issues['PC-2'].revision, title: 'Programar el pago', start_date: '2026-12-21', due_date: '2027-01-08', blocked_by: [issues['PC-1'].issue_id],
  });
  check(a.status === 200, `PC-1 blocks PC-2 (${a.status})`);
  await page.goto(`${BASE}/projects/${project}/timeline`);
  await page.waitForSelector('.tl-links', { timeout: 15000 });
  await quiet(page);
  let shown = await tips(page);
  check(shown.length === 2, `two arrows (${shown.length})`);
  check(await pointsAt(page, shown[0], 'PC-2') && await pointsAt(page, shown[1], 'PC-3'), 'each ends at the start of its bar');
  check(!shown[0].clash && shown[1].clash, 'only the second one clashes');
  check((await row(page, 'PC-3').locator('.tl-beside').innerText()) === 'empieza antes de acabar PC-2', 'and it is said in words');
  await page.screenshot({ path: `${OUT}/dependencies-timeline.png` });
  // The arrow follows the bar, and the clash goes once it starts later.
  const box = await bar(page, 'PC-3').boundingBox();
  const y = box.y + box.height / 2;
  await page.mouse.move(box.x + box.width / 2, y);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2 + 8 * 7, y, { steps: 8 });
  shown = await tips(page);
  check(await pointsAt(page, shown[1], 'PC-3'), 'the arrow follows the bar');
  await page.mouse.up();
  await until(page, () => !document.querySelector('.tl-bar.waiting') && !document.querySelector('.tl.dragging'));
  await quiet(page);
  shown = await tips(page);
  check(!shown[1].clash && await row(page, 'PC-3').locator('.tl-beside').count() === 0, 'a week later nothing clashes');
  check(same(await blockers('PC-3'), ['PC-2']), 'moving the bar keeps what blocks it');

  // On a phone, whose rows are taller.
  const phone = await browser.newContext({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, locale: 'es-ES' });
  await phone.request.post(`${BASE}/api/v1/sessions`, { data: { username: 'lucia.m', password: 'Clave-segura-1' } });
  await phone.clock.setFixedTime(TODAY);
  const small = await phone.newPage();
  watch(small);
  await small.goto(`${BASE}/projects/${project}/timeline`);
  await small.waitForSelector('.tl-links', { timeout: 15000 });
  await quiet(small);
  shown = await tips(small);
  check(await pointsAt(small, shown[0], 'PC-2') && await pointsAt(small, shown[1], 'PC-3'), 'phone: the arrows end at the bars');
  await small.screenshot({ path: `${OUT}/dependencies-phone.png` });

  check(errors.length === 0, `no page errors (${errors.join(' | ')})`);
  await browser.close();
  if (failures.length) {
    console.log(`\n${failures.length} failed`);
    process.exit(1);
  }
  console.log('\nall passed');
})();
