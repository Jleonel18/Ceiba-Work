// Browser smoke test of the issues on the board (E4-1, D44) and of moving one
// from the status selector of its panel (E4-3, D47), on the mounted
// page, at the width of a computer (1280 × 800) and of a phone (390 × 844).
//
// It checks what the scenarios of `ceiba-ui` cannot: that the modal of a new
// issue opens, stays inside the screen and creates the issue against the
// real server, that the card shows up in the first to-do column with its
// key, that a subtask shows its parent, and that choosing another status in
// the panel moves the card to that column and survives a reload, and that
// deleting from the panel (E4-8, D48) asks first, refuses an issue with
// children and makes a card go for good, and that watching an issue and its
// history (E4-7, D50) work: the watcher count and the toggle, kept after a
// reload, a comment with Markdown (E4-4, D49), and the history tab with the
// creation, the move and the comment, with times shown in local format.
//
// Needs a server on a new, empty database, serving the built interface, as
// `board.js` does (see there); it founds the organization itself, so it runs
// once per database.
//
// The stories it walks, read by `apps/web/tests/mvp_traceability.rs` (D58):
// Covers: E4-1, E4-3, E4-4, E4-7, E4-8
const { chromium } = require('playwright');
const { until } = require('./until');

const BASE = 'http://127.0.0.1:8080';
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };

// The keys of the cards of a column, in order.
const cards = (page, column) => page.locator(`.kcol[aria-label^="${column}"] .card .key`).allInnerTexts();

(async () => {
  const browser = await chromium.launch();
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
    await page.goto(`${BASE}/projects/${project}`);
    await page.waitForSelector('.kcol[data-status]', { timeout: 15000 });
    // The workflow is prepared by a reaction: wait for its columns.
    check((await page.locator('.kcol .kcol-empty').count()) === 3, `${tag}: every column says it has no issues`);

    // An epic, then a story under it, then a subtask of the story.
    for (const [type, title, parent] of [
      ['Épica', 'Acceso', null],
      ['Historia', 'Iniciar sesión con correo', `${key}-1`],
      ['Subtarea', 'Pantalla de acceso', `${key}-2`],
    ]) {
      await page.getByRole('button', { name: 'Nueva tarea' }).click();
      await page.waitForSelector('dialog[open] #issue-title-input');
      await page.locator('dialog[open] .seg.types label', { hasText: type }).click();
      await page.fill('#issue-title-input', title);
      if (parent) {
        const value = await page.locator('#issue-parent option', { hasText: parent }).getAttribute('value');
        await page.selectOption('#issue-parent', value);
      }
      if (type === 'Subtarea') {
        const box = await page.locator('dialog[open]').boundingBox();
        const viewport = page.viewportSize();
        check(box.x >= 0 && box.x + box.width <= viewport.width, `${tag}: the modal is inside the screen`);
        await page.screenshot({ path: `${OUT}/issues-modal-${tag}.png` });
      }
      await page.locator('dialog[open] button[type=submit]').click();
      await page.waitForSelector('dialog[open]', { state: 'detached' });
    }
    await until(page, () => document.querySelectorAll('.card').length === 3);
    check(JSON.stringify(await cards(page, 'Por hacer')) === JSON.stringify([`${key}-1`, `${key}-2`, `${key}-3`]), `${tag}: the cards are in «Por hacer», by number`);
    check((await page.locator('.card', { hasText: `${key}-3` }).locator('.card-parent').innerText()).includes(`${key}-2`), `${tag}: the subtask shows its parent`);
    check((await page.locator('.notice').first().innerText()).includes(`${key}-3`), `${tag}: the notice tells the issue created`);
    const width = await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth);
    check(width, `${tag}: the page does not scroll sideways`);
    await page.screenshot({ path: `${OUT}/issues-board-${tag}.png` });

    // Moving the story from the status selector of its panel (E4-3).
    await page.locator(`.card[aria-label^="${key}-2 "]`).click();
    await page.waitForSelector('dialog[open] #issue-status');
    const statuses = await page.$$eval('#issue-status option', (options) => options.map((o) => o.textContent.trim()));
    check(JSON.stringify(statuses) === JSON.stringify(['Por hacer', 'En curso', 'Hecho']), `${tag}: the panel offers every status (${statuses})`);
    const doing = await page.locator('#issue-status option', { hasText: 'En curso' }).getAttribute('value');
    // A move the server refuses: the selector goes back to the status stored.
    const toDo = await page.locator('#issue-status').inputValue();
    // The route stays for the whole pass and lets every later move through.
    // With `{ times: 1 }`, Playwright stops intercepting when it runs out,
    // and a request caught at that moment (the reload of the panel that the
    // refusal starts) could stay open for ever, so `networkidle` never came.
    let statusRefused = false;
    await page.route('**/issues/*/status', (route) => {
      if (statusRefused) return route.continue();
      statusRefused = true;
      return route.fulfill({
        status: 409, contentType: 'application/json',
        body: JSON.stringify({ error: { code: 'status_retiring', message: 'retiring' } }),
      });
    });
    await page.selectOption('#issue-status', doing);
    await page.waitForSelector('dialog[open] .notice');
    await page.waitForLoadState('networkidle');
    check((await page.locator('#issue-status').inputValue()) === toDo, `${tag}: a refused move shows the status stored again`);
    await page.selectOption('#issue-status', doing);
    await until(page, () => !document.querySelector('#issue-status:disabled'));
    await page.waitForLoadState('networkidle');
    const panel = await page.locator('dialog[open]').boundingBox();
    const screen = page.viewportSize();
    check(panel.x >= 0 && panel.x + panel.width <= screen.width, `${tag}: the panel is inside the screen`);
    check((await page.locator('#issue-status').inputValue()) === doing, `${tag}: the selector shows the new status`);
    await page.screenshot({ path: `${OUT}/issues-move-${tag}.png` });
    await page.keyboard.press('Escape');
    await page.waitForSelector('dialog[open]', { state: 'detached' });
    check(JSON.stringify(await cards(page, 'En curso')) === JSON.stringify([`${key}-2`]), `${tag}: the card moved to «En curso»`);
    check(JSON.stringify(await cards(page, 'Por hacer')) === JSON.stringify([`${key}-1`, `${key}-3`]), `${tag}: «Por hacer» keeps the others`);

    // After reading again, the issues are still there, and the move too.
    await page.reload();
    await until(page, () => document.querySelectorAll('.card').length === 3);
    check(true, `${tag}: the issues survive a reload`);
    check(JSON.stringify(await cards(page, 'En curso')) === JSON.stringify([`${key}-2`]), `${tag}: the move survives a reload`);

    // A comment with Markdown, rendered in the panel (E4-4, D49).
    await page.locator(`.card[aria-label^="${key}-2 "]`).click();
    await page.waitForSelector('dialog[open] #new-comment');
    await page.fill('#new-comment', '**Listo** para revisar');
    await page.getByRole('button', { name: 'Comentar' }).click();
    await page.waitForSelector('dialog[open] .comment-body strong');
    check((await page.locator('dialog[open] .comment-body').innerText()).includes('Listo'), `${tag}: the comment is shown`);
    await page.screenshot({ path: `${OUT}/issues-comment-${tag}.png` });
    await page.keyboard.press('Escape');
    await page.waitForSelector('dialog[open]', { state: 'detached' });
    await page.reload();
    await until(page, () => document.querySelectorAll('.card').length === 3);
    await page.locator(`.card[aria-label^="${key}-2 "]`).click();
    await page.waitForSelector('dialog[open] .comment-body');
    check((await page.locator('dialog[open] .comment-body').innerText()).includes('Listo'), `${tag}: the comment survives a reload`);
    await page.keyboard.press('Escape');
    await page.waitForSelector('dialog[open]', { state: 'detached' });

    // Watching the issue and reading its history (E4-7, D50).
    const watchButton = (name) => page.locator('dialog[open] .issue-watchers button', { hasText: name });
    const watcherCount = () => page.locator('dialog[open] .watcher-count').innerText().then((text) => text.replace(/\s+/g, ' ').trim());
    await page.locator(`.card[aria-label^="${key}-2 "]`).click();
    await page.waitForSelector('dialog[open] .watcher-count');
    check((await watcherCount()) === '0 observando', `${tag}: the issue starts with no watchers (${await watcherCount()})`);
    check((await watchButton('Observar').getAttribute('aria-pressed')) === 'false', `${tag}: the toggle offers «Observar»`);
    await watchButton('Observar').click();
    await until(page, () => {
      const b = document.querySelector('dialog[open] .issue-watchers button');
      return b && b.textContent.trim() === 'Dejar de observar' && b.getAttribute('aria-pressed') === 'true' && !b.disabled;
    });
    check((await watcherCount()) === '1 observando', `${tag}: the count shows one watcher (${await watcherCount()})`);
    check((await page.locator('dialog[open] .watcher-names').innerText()).includes('lucia.m'), `${tag}: the watchers list names lucia.m`);
    await page.keyboard.press('Escape');
    await page.waitForSelector('dialog[open]', { state: 'detached' });
    await page.reload();
    await until(page, () => document.querySelectorAll('.card').length === 3);
    await page.locator(`.card[aria-label^="${key}-2 "]`).click();
    await page.waitForSelector('dialog[open] .watcher-count');
    check((await watcherCount()) === '1 observando', `${tag}: the watcher survives a reload`);
    check((await watchButton('Dejar de observar').getAttribute('aria-pressed')) === 'true', `${tag}: the toggle still offers «Dejar de observar»`);
    await page.locator('#issue-history-tab').click();
    await page.waitForSelector('#issue-history-panel .history-list li');
    const entries = await page.$$eval('#issue-history-panel .history-list li', (items) => items.map((li) => li.querySelector('span').textContent.trim()));
    check(entries.some((e) => e.includes('lucia.m creó la tarea')), `${tag}: the history shows the creation (${entries.join(' | ')})`);
    check(entries.some((e) => e.includes('lucia.m movió la tarea de Por hacer a En curso')), `${tag}: the history shows the move`);
    check(entries.some((e) => e.includes('lucia.m comentó')), `${tag}: the history shows the comment`);
    const times = await page.$$eval('#issue-history-panel .history-list time', (nodes) => nodes.map((n) => ({ datetime: n.getAttribute('datetime'), text: n.textContent.trim() })));
    check(times.length > 0 && times.every((t) => t.datetime && !/\d{4}-\d{2}-\d{2}T/.test(t.text)), `${tag}: every time has a datetime and is shown local (${times.map((t) => t.text).join(' | ')})`);
    await page.screenshot({ path: `${OUT}/issues-history-${tag}.png` });
    // Unwatch, so the next pass starts from no watchers.
    await watchButton('Dejar de observar').click();
    await until(page, () => {
      const b = document.querySelector('dialog[open] .issue-watchers button');
      return b && b.textContent.trim() === 'Observar' && !b.disabled;
    });
    check((await watcherCount()) === '0 observando', `${tag}: unwatching leaves no watchers`);
    await page.keyboard.press('Escape');
    await page.waitForSelector('dialog[open]', { state: 'detached' });

    // Deleting from the panel (E4-8): the epic has a child, the subtask not.
    await page.locator(`.card[aria-label^="${key}-1 "]`).click();
    await page.getByRole('button', { name: 'Eliminar', exact: true }).click();
    await page.getByRole('button', { name: 'Sí, eliminar' }).click();
    // The confirmation is a notice too: wait for the refusal itself.
    const refused = await page.locator('dialog[open] .notice', { hasText: 'Esta tarea tiene hijas' })
      .waitFor({ timeout: 10000 }).then(() => true, () => false);
    check(refused, `${tag}: an issue with children is not deleted`);
    await page.keyboard.press('Escape');
    await page.waitForSelector('dialog[open]', { state: 'detached' });
    await page.locator(`.card[aria-label^="${key}-3 "]`).click();
    await page.getByRole('button', { name: 'Eliminar', exact: true }).click();
    check((await page.locator('dialog[open]').innerText()).includes('¿Eliminar esta tarea?'), `${tag}: deleting asks first`);
    check(await page.locator('#issue-status').isDisabled(), `${tag}: no move while a deletion is confirmed`);
    await page.screenshot({ path: `${OUT}/issues-delete-${tag}.png` });
    await page.getByRole('button', { name: 'Sí, eliminar' }).click();
    await page.waitForSelector('dialog[open]', { state: 'detached' });
    await until(page, () => document.querySelectorAll('.card').length === 2);
    check(JSON.stringify(await cards(page, 'Por hacer')) === JSON.stringify([`${key}-1`]), `${tag}: the deleted card is gone`);
    await page.reload();
    await until(page, () => document.querySelectorAll('.card').length === 2);
    check(true, `${tag}: the deletion survives a reload`);
    check(errors.length === 0, `${tag}: no errors on the page ${errors.join(' | ')}`);
    await context.close();
  }
  await browser.close();
  console.log(failures.length ? `\n${failures.length} failed` : '\nall passed');
  process.exit(failures.length ? 1 : 0);
})();
