// Browser smoke test of the columns of the board (E5-5, D98), on the mounted
// page, at the width of a computer (1280 × 800) and of a phone (390 × 844).
//
// Against the real server: the «Board columns» window joins two statuses
// into a named column that survives a reload; a card dropped on it takes
// its first status, next to a card in the other one (the request says
// which, `neighbour_status`); reordering inside it keeps the status; the
// column moves whole from its menu; and the window separates the statuses
// again. A column takes a limit through the window (E5-2, D99), is marked
// when a card takes it over, keeps it after a reload and loses it when the
// field is left blank. A mouse drags on the computer and a finger (CDP touch
// input) on the phone, where the controls of the window are at least 44 px
// high. The page never scrolls sideways.
//
// Needs a server on a new, empty database, serving the built interface:
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
//   node apps/web/smoke/columns.js <folder for the screenshots>
//
// It founds the organization itself, so it runs once per database.
//
// The stories it walks, read by `apps/web/tests/mvp_traceability.rs` (D58):
// Covers: E5-5, E5-2
const { chromium } = require('playwright');
const { until } = require('./until');

const BASE = 'http://127.0.0.1:8080';
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

const names = (page) => page.$$eval('.kcol[data-status] h3', (hs) => hs.map((h) => h.textContent.trim()));
const column = (page, name) => page.locator(`.kcol[aria-label^="${name}"]`);
const keysOf = (page, name) => column(page, name).locator('.card .key').allInnerTexts();
const cardOf = (page, key) => page.locator(`.card[aria-label^="${key} "]`);
// The status a card says, or nothing.
const statusOf = async (page, key) => (await cardOf(page, key).locator('.card-status').allInnerTexts())[0] ?? null;

// Waits until no change of the board is on its way.
async function settled(page) {
  await until(page, () => !document.querySelector('.grip:disabled')
    && !document.querySelector('.card.waiting') && !document.querySelector('.kanban.dragging'));
  await page.waitForLoadState('networkidle');
}

async function reloaded(page) {
  await page.reload();
  await until(page, () => document.querySelectorAll('.card').length === 4);
  await settled(page);
}

async function noPageScroll(page, tag, where) {
  const wide = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
  check(!wide, `${tag}: the page does not scroll sideways ${where}`);
}

async function columnsAre(page, expected, what) {
  await until(page, (wanted) => JSON.stringify([...document.querySelectorAll('.kcol[data-status] h3')]
    .map((h) => h.textContent.trim())) === wanted, JSON.stringify(expected), { timeout: 10000 }).catch(() => {});
  check(same(await names(page), expected), `${what} (${await names(page)})`);
}

// Brings the column to the top of the screen and the left edge of the board,
// and waits for it to stop.
async function bringColumn(page, name) {
  await column(page, name).evaluate((el) => el.scrollIntoView({ inline: 'start', block: 'start', behavior: 'instant' }));
  await page.waitForTimeout(400);
}

// Drags the card `key` to the point `aim` finds, once the card is in view:
// with the mouse, or with a finger that holds it first.
async function drag(page, tag, key, from, aim) {
  const card = cardOf(page, key);
  await bringColumn(page, from);
  const box = await card.boundingBox();
  const x = box.x + box.width / 2;
  const y = box.y + Math.min(box.height / 2, 24);
  const to = await aim();
  if (tag === 'computer') {
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x, y + 8, { steps: 2 });
    await page.mouse.move(to.x, to.y, { steps: 10 });
    await page.mouse.up();
  } else {
    const cdp = await page.context().newCDPSession(page);
    const touch = (type, points) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: points });
    await touch('touchStart', [{ x, y, id: 1 }]);
    await page.waitForTimeout(500);
    for (let i = 1; i <= 8; i += 1) {
      await touch('touchMove', [{ x: x + ((to.x - x) * i) / 8, y: y + ((to.y - y) * i) / 8, id: 1 }]);
    }
    await touch('touchEnd', []);
    await cdp.detach();
  }
  await settled(page);
}

// A point of the column that is on screen and away from the edge of the
// board that scrolls it, at the height `y`.
async function pointIn(page, name, y) {
  const box = await column(page, name).boundingBox();
  const board = await page.locator('.kanban').boundingBox();
  const right = Math.min(board.x + board.width - 48, box.x + box.width);
  return { x: (box.x + right) / 2, y };
}

// Chooses a status in the panel of an issue.
async function setStatus(page, key, status) {
  await cardOf(page, key).click();
  await page.waitForSelector('#issue-status');
  await page.selectOption('#issue-status', { label: status });
  await page.waitForSelector('#issue-status[aria-busy="false"]');
  await page.waitForLoadState('networkidle');
  await page.keyboard.press('Escape');
  await page.waitForSelector('dialog[open]', { state: 'detached' });
}

// The controls of the window are big enough for a finger.
async function checkTargets(page, tag) {
  const small = await page.$$eval('dialog[open] select, dialog[open] input, dialog[open] button', (controls) => controls
    .map((el) => ({ what: el.id || el.className || el.textContent.trim(), box: el.getBoundingClientRect() }))
    .filter(({ box }) => box.height < 43.5 || box.width < 43.5)
    .map(({ what, box }) => `${what} ${Math.round(box.width)}×${Math.round(box.height)}`));
  check(small.length === 0, `${tag}: the controls of the window are at least 44 px (${small.join(', ')})`);
  const inside = await page.$eval('dialog[open]', (el) => el.scrollWidth <= el.clientWidth);
  check(inside, `${tag}: the window does not scroll sideways`);
}

async function saveColumns(page) {
  await page.locator('dialog[open] button[type=submit]').click();
  await page.waitForSelector('dialog[open]', { state: 'detached' });
  await settled(page);
}

(async () => {
  const browser = await chromium.launch();

  // The organization and a project per width, through the API.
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
    r = await context.request.post(`${BASE}/api/v1/sessions`, { data: { username: 'lucia.m', password: 'Clave-segura-1' } });
    check(r.status() === 201 || r.status() === 200, `${tag}: sign in (${r.status()})`);
    const key = tag === 'computer' ? 'PC' : 'MOV';
    r = await context.request.post(`${BASE}/api/v1/organizations/${org}/projects`, { data: {
      name: `Portal ${tag}`, key, template: 'scrum', language: 'es',
    } });
    check(r.status() === 201, `${tag}: create the project (${r.status()})`);
    const project = (await r.json()).project_id;
    const [one, two, three, four] = [1, 2, 3, 4].map((n) => `${key}-${n}`);

    const page = await context.newPage();
    const errors = [];
    page.on('pageerror', (e) => errors.push(e.message));
    // Anything the Content-Security-Policy refused (D61).
    page.on('console', (m) => { if (/Content Security Policy/.test(m.text())) errors.push(m.text()); });
    const moves = [];
    page.on('request', (req) => {
      if (req.method() === 'PUT' && /\/issues\/[^/]+\/status$/.test(req.url())) moves.push(req.postDataJSON());
    });
    await page.goto(`${BASE}/projects/${project}`);
    await page.waitForSelector('.kcol[data-status]', { timeout: 15000 });

    // A fourth status and four issues, two of them in «En curso» and one in
    // «En revisión».
    await page.locator('.kcol.add > button').click();
    await page.fill('#new-status', 'En revisión');
    await page.keyboard.press('Enter');
    await columnsAre(page, ['Por hacer', 'En curso', 'Hecho', 'En revisión'], `${tag}: a new status arrives in its own column`);
    await page.keyboard.press('Escape');
    for (let n = 1; n <= 4; n += 1) {
      await page.getByRole('button', { name: 'Nueva tarea' }).click();
      await page.waitForSelector('dialog[open] #issue-title-input');
      await page.fill('#issue-title-input', `Tarjeta ${n}`);
      await page.locator('dialog[open] button[type=submit]').click();
      await page.waitForSelector('dialog[open]', { state: 'detached' });
      await until(page, (count) => document.querySelectorAll('.card').length === count, n);
    }
    await setStatus(page, two, 'En curso');
    await setStatus(page, three, 'En revisión');
    await setStatus(page, four, 'En curso');
    const workflow = async () => (await context.request.get(`${BASE}/api/v1/organizations/${org}/projects/${project}/workflow`)).json();
    const idOf = Object.fromEntries((await workflow()).statuses.map((s) => [s.name, s.status_id]));

    // Join «En revisión» to «En curso» and name the column.
    await page.locator('#board-columns').click();
    await page.waitForSelector('dialog[open] .draft');
    check(await page.locator('.draft-column').count() === 4, `${tag}: the window has a box per column`);
    await page.selectOption('select[aria-label="Columna de En revisión"]', { label: 'En curso' });
    const name = page.locator('dialog[open] input[id^="draft-name-"]');
    check(await name.inputValue() === 'En curso', `${tag}: the joined column starts with the name of the status`);
    await name.fill('');
    await page.locator('dialog[open] button[type=submit]').click();
    await page.waitForSelector('dialog[open] .err');
    check((await page.innerText('dialog[open] .err')).includes('Escribe un nombre'), `${tag}: a missing name is flagged under its field`);
    await name.fill('Desarrollo');
    if (tag === 'phone') await checkTargets(page, tag);
    await noPageScroll(page, tag, 'with the window open');
    await page.screenshot({ path: `${OUT}/${tag}-columns-window.png` });
    await saveColumns(page);
    await columnsAre(page, ['Por hacer', 'Desarrollo', 'Hecho'], `${tag}: the two statuses are one column`);
    await reloaded(page);
    await columnsAre(page, ['Por hacer', 'Desarrollo', 'Hecho'], `${tag}: the column survives a reload`);
    check(same(await keysOf(page, 'Desarrollo'), [two, three, four]), `${tag}: it has the cards of both statuses (${await keysOf(page, 'Desarrollo')})`);
    check(await statusOf(page, three) === 'Estado: En revisión', `${tag}: a card of the joined column says its status`);
    check(await statusOf(page, one) === null, `${tag}: a card of a column of one status does not`);
    await noPageScroll(page, tag, 'with a joined column');
    await page.screenshot({ path: `${OUT}/${tag}-columns-joined.png`, fullPage: true });

    // A card dropped on it, below the one in «En revisión».
    let sent = moves.length;
    await drag(page, tag, one, 'Por hacer', async () => {
      const last = await cardOf(page, four).boundingBox();
      return pointIn(page, 'Desarrollo', last.y + 4);
    });
    check(same(await keysOf(page, 'Desarrollo'), [two, three, one, four]), `${tag}: the card lands where it was dropped (${await keysOf(page, 'Desarrollo')})`);
    check(await statusOf(page, one) === 'Estado: En curso', `${tag}: it takes the first status of the column`);
    const dropped = moves[sent] || {};
    check(moves.length === sent + 1 && dropped.to === idOf['En curso'] && dropped.neighbour_status === idOf['En revisión'],
      `${tag}: the move names the status of the neighbour (${JSON.stringify(dropped)})`);

    // Reordering inside the column keeps the status.
    sent = moves.length;
    await drag(page, tag, three, 'Desarrollo', async () => {
      const first = await cardOf(page, two).boundingBox();
      return { x: first.x + first.width / 2, y: first.y + 4 };
    });
    const order = [three, two, one, four];
    check(same(await keysOf(page, 'Desarrollo'), order), `${tag}: the card goes to the top (${await keysOf(page, 'Desarrollo')})`);
    const raised = moves[sent] || {};
    check(raised.from === idOf['En revisión'] && raised.to === idOf['En revisión'] && raised.neighbour_status === idOf['En curso'],
      `${tag}: reordering keeps the status (${JSON.stringify(raised)})`);
    await reloaded(page);
    check(same(await keysOf(page, 'Desarrollo'), order), `${tag}: the order survives a reload`);
    check(await statusOf(page, three) === 'Estado: En revisión', `${tag}: and so does its status`);

    // The column moves whole, from its menu.
    await column(page, 'Desarrollo').locator('.more').click();
    await page.waitForSelector('#column-menu');
    const items = await page.locator('#column-menu [role=menuitem]').allInnerTexts();
    check(['Configurar columnas', 'En curso', 'En revisión'].every((item) => items.some((text) => text.trim() === item)),
      `${tag}: its menu offers the window and each status (${items})`);
    await page.screenshot({ path: `${OUT}/${tag}-columns-menu.png` });
    await page.locator('#column-menu [role=menuitem]', { hasText: 'Mover a la izquierda' }).click();
    await columnsAre(page, ['Desarrollo', 'Por hacer', 'Hecho'], `${tag}: the column moves whole`);
    await settled(page);
    await reloaded(page);
    const moved = (await workflow()).statuses.map((s) => s.name);
    check(same(moved, ['En curso', 'En revisión', 'Por hacer', 'Hecho']), `${tag}: the server keeps the order (${moved})`);

    // Separate the statuses again, from the menu of the column.
    await column(page, 'Desarrollo').locator('.more').click();
    await page.locator('#column-menu [role=menuitem]', { hasText: 'Configurar columnas' }).click();
    await page.waitForSelector('dialog[open] .draft');
    await page.selectOption('select[aria-label="Columna de En revisión"]', 'apart');
    check(await page.locator('dialog[open] input[id^="draft-name-"]').count() === 0, `${tag}: a column left with one status loses its name`);
    await saveColumns(page);
    await columnsAre(page, ['En curso', 'En revisión', 'Por hacer', 'Hecho'], `${tag}: the statuses are apart again`);
    await reloaded(page);
    await columnsAre(page, ['En curso', 'En revisión', 'Por hacer', 'Hecho'], `${tag}: and stay apart after a reload`);
    check(same(await keysOf(page, 'En revisión'), [three]), `${tag}: each card is back in the column of its status`);
    check(await page.locator('.card-status').count() === 0, `${tag}: no card says its status`);
    await noPageScroll(page, tag, 'at the end');
    await page.screenshot({ path: `${OUT}/${tag}-columns-apart.png`, fullPage: true });

    // The limit of a column: «En revisión» has one card, and «En curso»,
    // to its left, three.
    const limitField = 'input[aria-label="Límite de tareas (opcional): En revisión"]';
    const head = () => column(page, 'En revisión').locator('.kcol-title .n');
    const headIs = async (text, over, what) => {
      await until(page, (wanted) => [...document.querySelectorAll('.kcol[data-status]')]
        .some((el) => el.querySelector('h3').textContent.trim() === 'En revisión'
          && el.querySelector('.n').textContent.trim() === wanted), text, { timeout: 10000 }).catch(() => {});
      const shown = (await head().innerText()).trim();
      const marked = await head().evaluate((el) => el.classList.contains('over'));
      const hidden = await column(page, 'En revisión').locator('.over-limit').allTextContents();
      check(shown === text && marked === over && same(hidden, over ? ['Por encima del límite'] : []),
        `${tag}: ${what} (${shown}, over: ${marked}, ${hidden})`);
    };
    const openColumns = async () => {
      await page.locator('#board-columns').click();
      await page.waitForSelector('dialog[open] .draft');
    };
    await openColumns();
    await page.fill(limitField, '0');
    await page.locator('dialog[open] button[type=submit]').click();
    await page.waitForSelector('dialog[open] .err');
    check((await page.innerText('dialog[open] .err')).includes('de 1 a 999'), `${tag}: a wrong limit is flagged under its field`);
    await page.locator(limitField).fill('');
    await page.locator(limitField).pressSequentially('1');
    check(await page.locator(limitField).evaluate((el) => el === document.activeElement), `${tag}: typing keeps the focus`);
    if (tag === 'phone') await checkTargets(page, tag);
    await noPageScroll(page, tag, 'with a limit in the window');
    await page.screenshot({ path: `${OUT}/${tag}-columns-limit-window.png` });
    await saveColumns(page);
    await headIs('1 / 1', false, 'at its limit the column is not marked');
    check((await column(page, 'En curso').locator('.kcol-title .n').innerText()).trim() === '3',
      `${tag}: a column without a limit shows the plain count`);

    await drag(page, tag, two, 'En curso', async () => {
      const last = await cardOf(page, three).boundingBox();
      return pointIn(page, 'En revisión', last.y + last.height + 4);
    });
    await headIs('2 / 1', true, 'a card dropped takes it over its limit');
    await bringColumn(page, 'En revisión');
    await noPageScroll(page, tag, 'with a column over its limit');
    await page.screenshot({ path: `${OUT}/${tag}-columns-over.png` });
    await reloaded(page);
    await headIs('2 / 1', true, 'the limit survives a reload');

    await openColumns();
    check(await page.locator(limitField).inputValue() === '1', `${tag}: the window shows the limit`);
    await page.locator(limitField).fill('');
    await saveColumns(page);
    await headIs('2', false, 'a blank field removes the limit');
    await reloaded(page);
    await headIs('2', false, 'and it stays removed');

    check(errors.length === 0, `${tag}: no errors on the page (${errors.join('; ')})`);
    await context.close();
  }

  await browser.close();
  console.log(failures.length ? `${failures.length} failed` : 'all passed');
  process.exit(failures.length ? 1 : 0);
})().catch((error) => { console.error(error); process.exit(1); });
