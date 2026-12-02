// Browser smoke test of the board of a project (E5-1, D39), on the mounted
// page, at the width of a computer (1280 × 800) and of a phone (390 × 844).
//
// It checks what the scenarios of `ceiba-ui` cannot: that the page never
// scrolls sideways while the board does, that the controls are big enough
// for a finger on a phone, that the menu and the form stay inside the
// screen, and that dragging, moving from the menu, adding and renaming a
// column, and creating and editing a sprint (E6-1, D52) work against the
// real server.
//
// The cards (E5-4, D54): on the computer, the mouse drags a card to another
// column and within its column (both survive a reload), dropping in the same
// place sends nothing, Escape puts the card back and a plain click opens the
// panel; on the phone, a real finger (CDP touch input) that holds a card
// lifts it and drags it without scrolling the board, while a quick swipe
// lifts nothing and scrolls it; in the panel, «Subir» and «Bajar» move
// the card one place, the ends are `aria-disabled`, and on the phone both
// buttons are at least 44 × 44 px.
//
// Needs a server on a new, empty database, serving the built interface:
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
//   node apps/web/smoke/board.js <folder for the screenshots>
//
// It founds the organization itself, so it runs once per database.
//
// The stories it walks, read by `apps/web/tests/mvp_traceability.rs` (D58):
// Covers: E5-1, E5-4, E6-1
const { chromium } = require('playwright');

const BASE = 'http://127.0.0.1:8080';
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };

// Waits until no change of the board is on its way.
async function settled(page) {
  await page.waitForFunction(() => !document.querySelector('.grip:disabled'));
  await page.waitForLoadState('networkidle');
}

async function names(page) {
  return page.$$eval('.kcol[data-status] h3', (hs) => hs.map((h) => h.textContent.trim()));
}

// The keys of the cards of a column, in order.
const column = (page, name) => page.locator(`.kcol[aria-label^="${name}"]`);
const keysOf = (page, name) => column(page, name).locator('.card .key').allInnerTexts();
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

// Waits until the cards are not waiting for the server and the board is quiet.
async function cardsSettled(page) {
  await page.waitForFunction(() => !document.querySelector('.card.waiting') && !document.querySelector('.kanban.dragging'));
  await page.waitForLoadState('networkidle');
}

async function reloaded(page, count) {
  await page.reload();
  await page.waitForFunction((n) => document.querySelectorAll('.card').length === n, count);
}

// A mouse drag: press on `card`, move past the slop, then to `to`. It leaves
// the button down when `release` is false.
async function mouseDrag(page, card, to, { release = true } = {}) {
  const from = await card.boundingBox();
  const x = from.x + from.width / 2;
  const y = from.y + from.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y + 8, { steps: 2 });
  await page.mouse.move(to.x, to.y, { steps: 10 });
  if (release) await page.mouse.up();
}

// A real finger on the card `key`, through the browser's own touch input
// (CDP), so the browser decides whether the board scrolls: the handlers see
// the pointer events and `touchmove` it makes, and a drag must stop the
// board from scrolling. The card's column is brought to the left edge, and
// the finger ends in the part of `targetName` that peeks in at the right,
// short of the edge where a drag scrolls the board (EDGE, 48 px).
// `hold` is how long it rests first; `swipe` moves it left instead, to
// scroll the board; `end` is `touchEnd` or `touchCancel`; `onKey` lands the
// finger on the card's key, inside the left edge of the board (D58).
async function touchDrag(page, key, targetName, { hold, swipe = false, end = 'touchEnd', onKey = false }) {
  const cdp = await page.context().newCDPSession(page);
  const touch = (type, points) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: points });
  const card = page.locator(`.card[aria-label^="${key} "]`);
  const scrolled = () => page.$eval('.kanban', (board) => board.scrollLeft);
  // A swipe before may still be gliding or snapping: the board must be
  // still before the card is measured and touched.
  const still = async () => {
    let last = await scrolled();
    for (let quiet = 0; quiet < 3;) {
      await page.waitForTimeout(100);
      const now = await scrolled();
      quiet = now === last ? quiet + 1 : 0;
      last = now;
    }
  };
  await still();
  await card.evaluate((el) => el.closest('.kcol').scrollIntoView({ inline: 'start', block: 'nearest', behavior: 'instant' }));
  await still();
  const scrollBefore = await scrolled();
  const c = await card.boundingBox();
  const x = onKey ? c.x + 12 : c.x + c.width / 2;
  const y = c.y + Math.min(c.height / 2, 24);
  const t = await column(page, targetName).boundingBox();
  const kb = await page.locator('.kanban').boundingBox();
  const edge = kb.x + kb.width - 48;
  const tx = swipe ? x - 160 : (t.x + Math.min(edge, t.x + t.width)) / 2;
  const ty = swipe ? y : t.y + 100;
  const aimed = swipe || (tx > t.x && tx < edge);
  await touch('touchStart', [{ x, y, id: 1 }]);
  await page.waitForTimeout(hold);
  for (let i = 1; i <= 8; i += 1) {
    await touch('touchMove', [{ x: x + ((tx - x) * i) / 8, y: y + ((ty - y) * i) / 8, id: 1 }]);
  }
  const state = await page.evaluate(() => ({
    lifted: document.querySelectorAll('.card.lifted').length,
    dragging: document.querySelector('.kanban.dragging') !== null,
  }));
  await touch(end, []);
  await cdp.detach();
  await page.waitForTimeout(400);
  const kb0 = await page.locator('.kanban').boundingBox();
  return { ...state, aimed, inEdge: x < kb0.x + 48, scrolled: (await scrolled()) !== scrollBefore };
}

async function noPageScroll(page, tag) {
  const wide = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
  check(!wide, `${tag}: the page does not scroll sideways`);
}

async function inViewport(page, selector, tag) {
  const box = await page.locator(selector).first().boundingBox();
  const vw = page.viewportSize().width;
  check(box && box.x >= 0 && box.x + box.width <= vw + 0.5, `${tag}: ${selector} is inside the screen`);
}

(async () => {
  const browser = await chromium.launch();

  // The organization, the session and a project, through the API.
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

    const page = await context.newPage();
    const errors = [];
    page.on('pageerror', (e) => errors.push(e.message));
    // Anything the Content-Security-Policy refused (D61).
    page.on('console', (m) => { if (/Content Security Policy/.test(m.text())) errors.push(m.text()); });
    const warnings = new Set();
    page.on('console', (m) => { if (m.text().includes('outside a reactive tracking context')) warnings.add(m.text().split('\n')[0]); });
    await page.goto(`${BASE}/projects/${project}`);
    await page.waitForSelector('.kcol[data-status]', { timeout: 15000 });
    check(JSON.stringify(await names(page)) === JSON.stringify(['Por hacer', 'En curso', 'Hecho']), `${tag}: the board shows the Scrum columns`);
    check(await page.locator('.ptabs a[aria-current=page]').innerText() === 'Tablero', `${tag}: the tab «Tablero» is the current one`);
    await noPageScroll(page, tag);
    await page.screenshot({ path: `${OUT}/${tag}-board.png`, fullPage: true });

    if (tag === 'phone') {
      const scrolls = await page.$eval('.kanban', (k) => k.scrollWidth > k.clientWidth);
      check(scrolls, 'phone: the board scrolls sideways inside itself');
      for (const selector of ['.kcol .grip', '.kcol .more', '.kcol.add > button']) {
        const box = await page.locator(selector).first().boundingBox();
        check(box && box.width >= 44 && box.height >= 44, `phone: ${selector} is big enough for a finger (${box && Math.round(box.width)}×${box && Math.round(box.height)})`);
      }
    }

    // The menu of a column, inside the screen.
    await page.locator('.kcol[data-status]').nth(1).locator('.more').click();
    await page.waitForSelector('#column-menu');
    await inViewport(page, '#column-menu', tag);
    await page.screenshot({ path: `${OUT}/${tag}-menu.png` });
    // From the keyboard: «Mover a la derecha».
    await page.locator('#column-menu [role=menuitem]', { hasText: 'Mover a la derecha' }).click();
    await page.waitForFunction(() => document.querySelectorAll('.kcol[data-status] h3')[2]?.textContent === 'En curso');
    check(JSON.stringify(await names(page)) === JSON.stringify(['Por hacer', 'Hecho', 'En curso']), `${tag}: «Mover a la derecha» moves the column`);
    await settled(page);

    // Dragging a column back.
    if (tag === 'computer') {
      const grip = page.locator('.kcol[data-status]').nth(2).locator('.grip');
      const target = await page.locator('.kcol[data-status]').nth(1).boundingBox();
      const from = await grip.boundingBox();
      await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
      await page.mouse.down();
      await page.mouse.move(target.x + 20, target.y + 100, { steps: 8 });
      await page.screenshot({ path: `${OUT}/${tag}-dragging.png` });
      await page.mouse.up();
    } else {
      // A finger holds the handle, then moves.
      await page.evaluate(async () => {
        const columns = document.querySelectorAll('.kcol[data-status]');
        const grip = columns[2].querySelector('.grip');
        // The focus went back to the menu button of the moved column, which
        // scrolled the board; bring the drop column and the handle into view,
        // as a person would before dragging.
        columns[1].scrollIntoView({ inline: 'start', block: 'nearest', behavior: 'instant' });
        await new Promise((ok) => requestAnimationFrame(() => ok()));
        const target = columns[1].getBoundingClientRect();
        const g = grip.getBoundingClientRect();
        const fire = (type, x, y) => grip.dispatchEvent(new PointerEvent(type, {
          bubbles: true, cancelable: true, pointerId: 7, pointerType: 'touch', isPrimary: true, button: 0, clientX: x, clientY: y,
        }));
        fire('pointerdown', g.x + 5, g.y + 5);
        await new Promise((ok) => setTimeout(ok, 350));
        // Over the left half of the drop column, away from the edge that
        // scrolls the board while dragging.
        fire('pointermove', target.x + 100, target.y + 100);
        fire('pointerup', target.x + 100, target.y + 100);
      });
    }
    await page.waitForFunction(() => document.querySelectorAll('.kcol[data-status] h3')[1]?.textContent === 'En curso', null, { timeout: 5000 }).catch(() => {});
    check(JSON.stringify(await names(page)) === JSON.stringify(['Por hacer', 'En curso', 'Hecho']), `${tag}: dragging a column moves it`);
    await settled(page);
    r = await context.request.get(`${BASE}/api/v1/organizations/${org}/projects/${project}/workflow`);
    const saved = (await r.json()).statuses.map((s) => s.name);
    check(JSON.stringify(saved) === JSON.stringify(['Por hacer', 'En curso', 'Hecho']), `${tag}: the server keeps the new order`);

    // Adding a status from the last column.
    await page.locator('.kcol.add > button').click();
    await page.waitForSelector('#new-status');
    await page.waitForTimeout(400);
    await inViewport(page, '.kcol.add.is-open', tag);
    await page.fill('#new-status', 'En revisión');
    await page.keyboard.press('Enter');
    await page.waitForFunction(() => [...document.querySelectorAll('.kcol[data-status] h3')].some((h) => h.textContent === 'En revisión'));
    check(await page.inputValue('#new-status') === '', `${tag}: the form stays open and empty after adding`);
    await page.screenshot({ path: `${OUT}/${tag}-added.png` });
    // A repeated name is explained under the field.
    await page.fill('#new-status', 'hecho');
    await page.keyboard.press('Enter');
    await page.waitForSelector('#new-status-error');
    check((await page.innerText('#new-status-error')).includes('Ya hay un estado con ese nombre'), `${tag}: a repeated name is explained`);
    await page.keyboard.press('Escape');

    // Renaming in the header.
    await page.locator('.kcol[data-status]').nth(1).locator('.more').click();
    await page.locator('#column-menu [role=menuitem]', { hasText: 'Renombrar' }).click();
    await page.waitForSelector('#rename-input');
    await page.fill('#rename-input', 'Haciendo');
    await page.keyboard.press('Enter');
    await page.waitForFunction(() => [...document.querySelectorAll('.kcol[data-status] h3')].some((h) => h.textContent === 'Haciendo'));
    check((await names(page)).includes('Haciendo'), `${tag}: renaming in the header works`);

    // The members tab and back.
    await page.locator('.ptabs a', { hasText: 'Miembros' }).click();
    await page.waitForURL(/\/members$/);
    check(page.url().endsWith(`/projects/${project}/members`), `${tag}: «Miembros» has its own address`);
    await page.locator('.ptabs a', { hasText: 'Tablero' }).click();
    await page.waitForSelector('.kcol[data-status]');

    // The cards of the board (E5-4, D54): four issues in the first column.
    const puts = [];
    page.on('request', (req) => { if (req.method() === 'PUT' && /\/issues\/[^/]+\/status$/.test(req.url())) puts.push(req.url()); });
    for (let n = 1; n <= 4; n += 1) {
      await page.getByRole('button', { name: 'Nueva tarea' }).click();
      await page.waitForSelector('dialog[open] #issue-title-input');
      await page.fill('#issue-title-input', `Tarjeta ${n}`);
      await page.locator('dialog[open] button[type=submit]').click();
      await page.waitForSelector('dialog[open]', { state: 'detached' });
      await page.waitForFunction((count) => document.querySelectorAll('.card').length === count, n);
    }
    const all = [1, 2, 3, 4].map((n) => `${key}-${n}`);
    check(same(await keysOf(page, 'Por hacer'), all), `${tag}: four cards in «Por hacer» (${await keysOf(page, 'Por hacer')})`);
    check(await page.locator('.card.draggable[aria-describedby="card-help"][aria-roledescription]').count() === 4, `${tag}: the cards of a writer are draggable and described`);
    const cardOf = (k) => page.locator(`.card[aria-label^="${k} "]`);

    if (tag === 'computer') {
      // To another column, with the gap drawn while dragging.
      const doing = await column(page, 'Haciendo').boundingBox();
      const intoDoing = { x: doing.x + doing.width / 2, y: doing.y + 120 };
      await mouseDrag(page, cardOf(all[0]), intoDoing, { release: false });
      check(await page.locator('.card.lifted').count() === 1, `${tag}: the dragged card is lifted`);
      check(await page.locator('.kanban.dragging').count() === 1, `${tag}: the board shows it is dragging`);
      check(await column(page, 'Haciendo').locator('.kcol-body.gap-end').count() === 1, `${tag}: the empty column draws the gap at its end`);
      await page.screenshot({ path: `${OUT}/${tag}-card-dragging.png` });
      await page.mouse.up();
      await cardsSettled(page);
      check(same(await keysOf(page, 'Haciendo'), [all[0]]) && same(await keysOf(page, 'Por hacer'), all.slice(1)), `${tag}: dragging a card to another column moves it`);
      await reloaded(page, 4);
      check(same(await keysOf(page, 'Haciendo'), [all[0]]) && same(await keysOf(page, 'Por hacer'), all.slice(1)), `${tag}: the card stays in its new column after a reload`);

      // Within its column: the last card above the first.
      const first = await cardOf(all[1]).boundingBox();
      await mouseDrag(page, cardOf(all[3]), { x: first.x + first.width / 2, y: first.y + 4 }, { release: false });
      check(await page.locator(`.card.gap-above[aria-label^="${all[1]} "]`).count() === 1, `${tag}: the gap is drawn above the card it would land over`);
      await page.mouse.up();
      await cardsSettled(page);
      const reordered = [all[3], all[1], all[2]];
      check(same(await keysOf(page, 'Por hacer'), reordered), `${tag}: dragging within the column reorders it (${await keysOf(page, 'Por hacer')})`);
      await reloaded(page, 4);
      check(same(await keysOf(page, 'Por hacer'), reordered), `${tag}: the new order survives a reload`);

      // The same place: nothing is sent.
      let before = puts.length;
      const own = await cardOf(all[1]).boundingBox();
      await mouseDrag(page, cardOf(all[1]), { x: own.x + own.width / 2, y: own.y + own.height / 2 + 10 });
      await cardsSettled(page);
      check(puts.length === before, `${tag}: dropping in the same place sends no request`);
      check(same(await keysOf(page, 'Por hacer'), reordered), `${tag}: dropping in the same place changes nothing`);

      // Escape puts the card back.
      before = puts.length;
      await mouseDrag(page, cardOf(all[2]), intoDoing, { release: false });
      check(await page.locator('.card.lifted').count() === 1, `${tag}: a card is lifted before Escape`);
      await page.keyboard.press('Escape');
      await page.mouse.up();
      await cardsSettled(page);
      check(await page.locator('.card.lifted').count() === 0 && await page.locator('.kanban.dragging').count() === 0, `${tag}: Escape ends the drag`);
      check(puts.length === before && same(await keysOf(page, 'Por hacer'), reordered), `${tag}: Escape sends nothing and the card is back`);

      // A plain click opens the panel, a dragged card does not.
      await cardOf(all[1]).click();
      await page.waitForSelector('dialog[open] #issue-status');
      check(await page.locator('dialog[open] #issue-status').count() === 1, `${tag}: a plain click on a card opens the panel`);
      await page.keyboard.press('Escape');
      await page.waitForSelector('dialog[open]', { state: 'detached' });
    }

    if (tag === 'phone') {
      // A quick swipe, without holding, lifts nothing: the board scrolls.
      let before = puts.length;
      let state = await touchDrag(page, all[0], 'Haciendo', { hold: 30, swipe: true });
      check(state.lifted === 0 && !state.dragging, `${tag}: a quick swipe does not lift a card`);
      check(state.scrolled, `${tag}: a quick swipe scrolls the board`);
      check(await page.locator('.card.lifted').count() === 0, `${tag}: no card is lifted after the swipe`);
      check(puts.length === before && same(await keysOf(page, 'Por hacer'), all), `${tag}: the swipe moves nothing`);
      // A finger that holds, then moves, drags the card to another column,
      // and the board does not scroll under it.
      state = await touchDrag(page, all[0], 'Haciendo', { hold: 350 });
      check(state.aimed, `${tag}: the finger ends inside «Haciendo», short of the edge`);
      check(state.lifted === 1 && state.dragging, `${tag}: a long press lifts the card`);
      check(!state.scrolled, `${tag}: dragging a card does not scroll the board`);
      await cardsSettled(page);
      check(same(await keysOf(page, 'Haciendo'), [all[0]]) && same(await keysOf(page, 'Por hacer'), all.slice(1)), `${tag}: a long press and a move drags the card to another column`);
      await reloaded(page, 4);
      check(same(await keysOf(page, 'Haciendo'), [all[0]]), `${tag}: the touch move survives a reload`);
      // A cancelled touch puts a lifted card back.
      before = puts.length;
      state = await touchDrag(page, all[1], 'Haciendo', { hold: 350, end: 'touchCancel' });
      await cardsSettled(page);
      check(state.lifted === 1 && await page.locator('.card.lifted').count() === 0 && puts.length === before, `${tag}: a cancelled touch puts the card back`);
      // From the second column, a finger that lands on the card's key, inside
      // the left edge where a drag scrolls the board, still drags the card to
      // the next column: the edge does not scroll until the finger moves
      // toward it (D58).
      const order = await names(page);
      const next = order[order.indexOf('Haciendo') + 1];
      state = await touchDrag(page, all[0], next, { hold: 350, onKey: true });
      check(state.inEdge, `${tag}: the finger lands inside the left edge of the board`);
      check(state.aimed, `${tag}: the finger ends inside «${next}», short of the edge`);
      check(state.lifted === 1 && state.dragging, `${tag}: holding the card by its key lifts it`);
      check(!state.scrolled, `${tag}: the left edge does not scroll the board by itself`);
      await cardsSettled(page);
      check(same(await keysOf(page, next), [all[0]]) && same(await keysOf(page, 'Haciendo'), []), `${tag}: a card held by its key goes from the second column to the next one (${next}: ${await keysOf(page, next)})`);
    }

    // «Subir» and «Bajar» in the panel, on the three cards of «Por hacer».
    const todo = await keysOf(page, 'Por hacer');
    check(todo.length === 3, `${tag}: three cards left in «Por hacer» (${todo})`);
    const disabled = (id) => page.locator(id).getAttribute('aria-disabled').then((v) => v === 'true');
    const panelMoved = async () => {
      await page.waitForFunction(() => !document.querySelector('dialog[open] [aria-busy=true]') && !document.querySelector('.card.waiting'));
      await page.waitForLoadState('networkidle');
    };
    await cardOf(todo[0]).click();
    await page.waitForSelector('dialog[open] #issue-move-up');
    check(await disabled('#issue-move-up') && !await disabled('#issue-move-down'), `${tag}: the first card cannot go up, it can go down`);
    if (tag === 'phone') {
      for (const id of ['#issue-move-up', '#issue-move-down']) {
        const box = await page.locator(id).boundingBox();
        check(box && box.width >= 44 && box.height >= 44, `phone: ${id} is big enough for a finger (${box && Math.round(box.width)}×${box && Math.round(box.height)})`);
      }
    }
    await page.screenshot({ path: `${OUT}/${tag}-card-panel.png` });
    let before = puts.length;
    // Playwright waits for an `aria-disabled` button to be enabled: the
    // press is forced, as a person can still press it.
    await page.locator('#issue-move-up').click({ force: true });
    await page.waitForTimeout(300);
    check(puts.length === before, `${tag}: an unavailable «Subir» sends nothing`);
    await page.locator('#issue-move-down').click();
    await panelMoved();
    check(same(await keysOf(page, 'Por hacer'), [todo[1], todo[0], todo[2]]), `${tag}: «Bajar» moves the card one place (${await keysOf(page, 'Por hacer')})`);
    check(!await disabled('#issue-move-up') && !await disabled('#issue-move-down'), `${tag}: in the middle both buttons are available`);
    await page.locator('#issue-move-down').click();
    await panelMoved();
    check(same(await keysOf(page, 'Por hacer'), [todo[1], todo[2], todo[0]]) && await disabled('#issue-move-down'), `${tag}: the last card cannot go down`);
    await page.locator('#issue-move-up').click();
    await panelMoved();
    await page.locator('#issue-move-up').click();
    await panelMoved();
    check(same(await keysOf(page, 'Por hacer'), todo) && await disabled('#issue-move-up'), `${tag}: «Subir» moves it back to the top, where it is disabled`);
    await page.keyboard.press('Escape');
    await page.waitForSelector('dialog[open]', { state: 'detached' });
    await reloaded(page, 4);
    check(same(await keysOf(page, 'Por hacer'), todo), `${tag}: the order of the panel survives a reload`);
    check(await page.locator('.card-notice .notice[role=alert]').count() === 0, `${tag}: no refusal on the board after the moves`);
    await noPageScroll(page, `${tag} with the cards`);
    await page.screenshot({ path: `${OUT}/${tag}-cards.png`, fullPage: true });

    // Creating and editing a sprint through the project tab (E6-1).
    await page.locator('.ptabs a', { hasText: 'Sprints' }).click();
    await page.waitForURL(/\/sprints$/);
    await page.waitForSelector('.sprint-list', { state: 'attached' });
    check(await page.locator('.ptabs a[aria-current=page]').innerText() === 'Sprints', `${tag}: the tab «Sprints» is the current one`);
    await page.getByRole('button', { name: 'Crear sprint' }).click();
    await page.waitForSelector('dialog[open] #sprint-name');
    check(await page.inputValue('#sprint-name') === `${key} Sprint 1`, `${tag}: the new sprint has its suggested name`);
    await page.fill('#sprint-name', `${key} Sprint <i>humo</i>`);
    await page.fill('#sprint-goal', 'Comprobar la planificación en el navegador');
    await page.fill('#sprint-start', '2026-12-01');
    await page.fill('#sprint-end', '2026-12-14');
    await page.locator('dialog[open] button[type=submit]').click();
    await page.waitForSelector('dialog[open]', { state: 'detached' });
    const sprint = page.locator('.sprint-card').filter({ has: page.getByRole('heading', { name: `${key} Sprint <i>humo</i>` }) });
    await sprint.waitFor();
    // A name written by a person is painted as text, never as HTML (D52).
    check(await sprint.locator('h3').innerText() === `${key} Sprint <i>humo</i>`, `${tag}: the sprint name is shown as text`);
    check(await sprint.locator('h3 i').count() === 0, `${tag}: the sprint name adds no HTML element`);
    check((await sprint.locator('.sprint-state').innerText()) === 'Planificado', `${tag}: the new sprint is planned`);
    await sprint.getByRole('button', { name: 'Editar' }).click();
    await page.waitForSelector('dialog[open] #sprint-name');
    check(await page.inputValue('#sprint-name') === `${key} Sprint <i>humo</i>`, `${tag}: editing opens with the saved name`);
    check(await page.inputValue('#sprint-goal') === 'Comprobar la planificación en el navegador', `${tag}: editing opens with the saved goal`);
    await page.fill('#sprint-name', `${key} Sprint editado`);
    await page.fill('#sprint-goal', 'El sprint se creó y editó correctamente');
    await page.locator('dialog[open] button[type=submit]').click();
    await page.waitForSelector('dialog[open]', { state: 'detached' });
    const editedSprint = page.locator('.sprint-card').filter({ has: page.getByRole('heading', { name: `${key} Sprint editado` }) });
    await editedSprint.waitFor();
    check((await editedSprint.locator('.sprint-state').innerText()) === 'Planificado', `${tag}: the edited sprint remains planned`);
    check(!(await editedSprint.locator('.sprint-dates').innerText()).includes('2026-12-01'), `${tag}: sprint dates are not shown as raw ISO text`);
    await editedSprint.getByRole('button', { name: 'Editar' }).click();
    await page.waitForSelector('dialog[open] #sprint-name');
    check(await page.inputValue('#sprint-goal') === 'El sprint se creó y editó correctamente', `${tag}: the edited goal survives reopening`);
    check(await page.inputValue('#sprint-start') === '2026-12-01' && await page.inputValue('#sprint-end') === '2026-12-14', `${tag}: the dates survive editing`);
    await page.keyboard.press('Escape');
    await page.waitForSelector('dialog[open]', { state: 'detached' });
    await editedSprint.getByRole('button', { name: 'Iniciar' }).click();
    await page.waitForSelector('dialog[open] #sprint-start-title');
    const startDialog = page.locator('dialog[open]');
    check((await startDialog.innerText()).includes(`${key} Sprint editado`), `${tag}: start confirmation names the sprint`);
    check(!(await startDialog.locator('.sprint-dates').innerText()).includes('2026-12-01'), `${tag}: start confirmation formats the dates like the list`);
    await startDialog.getByRole('button', { name: 'Iniciar sprint' }).click();
    await page.waitForSelector('dialog[open] #sprint-start-title', { state: 'detached' });
    await page.waitForFunction((name) => [...document.querySelectorAll('.sprint-card')].some((card) =>
      card.querySelector('h3')?.textContent === name && card.querySelector('.sprint-state')?.textContent === 'Activo'), `${key} Sprint editado`);
    check((await editedSprint.locator('.sprint-state').innerText()) === 'Activo', `${tag}: the started sprint is active`);

    await page.locator('.ptabs a', { hasText: 'Tablero' }).click();
    await page.waitForSelector('.kcol[data-status]');
    await noPageScroll(page, `${tag} at the end`);
    await page.screenshot({ path: `${OUT}/${tag}-final.png`, fullPage: true });
    check(errors.length === 0, `${tag}: no errors on the page ${errors.join(' | ')}`);
    check(warnings.size === 0, `${tag}: no reads of the state outside a reactive context ${[...warnings].join(' | ')}`);
    await context.close();
  }
  await browser.close();
  console.log(failures.length ? `\n${failures.length} FAILED` : '\nall passed');
  process.exit(failures.length ? 1 : 0);
})();
