// Browser smoke test of the board of a project (E5-1, D39), on the mounted
// page, at the width of a computer (1280 × 800) and of a phone (390 × 844).
//
// It checks what the scenarios of `ceiba-ui` cannot: that the page never
// scrolls sideways while the board does, that the controls are big enough
// for a finger on a phone, that the menu and the form stay inside the
// screen, and that dragging, moving from the menu, adding and renaming a
// column, and creating and editing a sprint work against the real server.
//
// Needs a server on a new, empty database, serving the built interface:
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
//   node apps/web/smoke/board.js <folder for the screenshots>
//
// It founds the organization itself, so it runs once per database.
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
