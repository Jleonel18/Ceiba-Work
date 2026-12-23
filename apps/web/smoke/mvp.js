// Browser smoke test of the whole MVP of the server (E13-3, D58), on the
// mounted page against the real server, done only through the interface:
// nothing is prepared through the API.
//
// The walk of a team: the first person answers the questions of the
// first launch (E11-4), founds the organization (E1-1), signs out and in again (E1-3), creates a Scrum
// project (E2-1) and opens it from My projects (E2-2); a second person signs
// up with the team code (E1-2), joins with the project code (E3-5) and
// moves a card. Then: issues created from the board (E4-1), two sprints
// (E6-1), two issues planned from the edit form (E4-2, E6-2), the sprint
// started, cards dragged from column to column (E5-4; within a column is in
// `board.js`), the backlog ordered by dragging (E6-4), and the sprint closed
// with what is unfinished going to the next one (E6-3), which the server's delivery
// moves while the finished issue stays and leaves the board (D58).
//
// Four passes, each with its own project: Spanish and English (E13-5), at
// the width of a computer (1280 × 800, mouse) and of a phone (390 × 844, a
// real finger through CDP touch input). Founding, signing out and the
// second person (E1-1, E1-2, E3-5) happen once, in the first pass (Spanish,
// computer): the server is founded once, and the sign-ups without a session
// stay under the limit of D28. The other passes sign in, and the rest of the
// walk is in every pass. Every pass checks that the page never scrolls
// sideways, that no page error happens, that no write is refused, and that
// the moves and the order survive a reload.
//
// Needs a server on a new, empty database, serving the built interface:
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
//   node apps/web/smoke/mvp.js <folder for the screenshots>
//
// It founds the organization itself, so it runs once per database.
//
// With the interface deployed apart from the server (D59), CEIBA_SMOKE_BASE
// is the address of the interface, and the walk is the same: everything goes
// through the page, so the API is wherever the interface was built to call.
//
//   docker compose --profile split up -d --build
//   CEIBA_SMOKE_BASE=http://localhost:8081 node apps/web/smoke/mvp.js <folder>
//
// The stories it walks, read by `apps/web/tests/mvp_traceability.rs` (D58):
// Covers: E1-1, E1-2, E1-3, E2-1, E2-2, E3-5, E4-1, E4-2, E5-4, E6-1, E6-2, E6-3, E6-4, E11-4, E13-3, E13-5
const { chromium } = require('playwright');
const { until } = require('./until');

const BASE = process.env.CEIBA_SMOKE_BASE || 'http://127.0.0.1:8080';
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

const TEXTS = {
  es: {
    orgName: 'Nombre de la organización', username: 'Nombre de usuario', email: 'Correo', password: 'Contraseña',
    team: 'En equipo', goOn: 'Continuar', found: 'Crear la organización', signOut: 'Cerrar sesión', enter: 'Entrar', teamCode: 'Código del equipo',
    createAccount: 'Crear mi cuenta', join: 'Unirme con un código', joinButton: 'Unirme', open: 'Abrir',
    createProject: 'Crear proyecto', name: 'Nombre', newIssue: 'Nueva tarea', board: 'Tablero', backlog: 'Backlog',
    sprints: 'Sprints', members: 'Miembros', createSprint: 'Crear sprint', start: 'Iniciar', startSprint: 'Iniciar sprint',
    close: 'Cerrar', closeSprint: 'Cerrar sprint', edit: 'Editar', save: 'Guardar',
    todo: 'Por hacer', doing: 'En curso', done: 'Hecho',
  },
  en: {
    orgName: 'Organization name', username: 'Username', email: 'Email', password: 'Password',
    team: 'With a team', goOn: 'Continue', found: 'Create the organization', signOut: 'Sign out', enter: 'Sign in', teamCode: 'Team code',
    createAccount: 'Create my account', join: 'Join with a code', joinButton: 'Join', open: 'Open',
    createProject: 'Create project', name: 'Name', newIssue: 'New issue', board: 'Board', backlog: 'Backlog',
    sprints: 'Sprints', members: 'Members', createSprint: 'Create sprint', start: 'Start', startSprint: 'Start sprint',
    close: 'Close', closeSprint: 'Close sprint', edit: 'Edit', save: 'Save',
    todo: 'To do', doing: 'In progress', done: 'Done',
  },
};

const PASSES = [
  { lang: 'es', device: 'computer', project: 'Portal de clientes', key: 'PC', found: true },
  { lang: 'en', device: 'computer', project: 'Mobile app', key: 'MA' },
  { lang: 'es', device: 'phone', project: 'Tienda en línea', key: 'TL' },
  { lang: 'en', device: 'phone', project: 'Release planning', key: 'RP' },
];

const contextOptions = (lang, device) => (device === 'phone'
  ? { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, locale: lang === 'es' ? 'es-MX' : 'en-US' }
  : { viewport: { width: 1280, height: 800 }, locale: lang === 'es' ? 'es-ES' : 'en-GB' });

const column = (page, name) => page.locator(`.kcol[aria-label^="${name}"]`);
const keysOf = (page, name) => column(page, name).locator('.card .key').allInnerTexts();
const card = (page, key) => page.locator(`.card[aria-label^="${key} "]`);
const row = (page, key) => page.locator(`.backlog-row:has(.key:text-is("${key}"))`);

// The requests to the API on their way, per page. `networkidle` alone does
// not wait for them: in this single-page app a click does not navigate, and
// the load state reached at the last navigation answers at once.
const pending = new WeakMap();
function track(page) {
  pending.set(page, 0);
  const api = (r) => r.url().includes('/api/');
  page.on('request', (r) => { if (api(r)) pending.set(page, pending.get(page) + 1); });
  const done = (r) => { if (api(r)) pending.set(page, pending.get(page) - 1); };
  page.on('requestfinished', done);
  page.on('requestfailed', done);
}

// Waits until no request to the API has been on its way for 300 ms, at
// most 15 s.
async function quiet(page) {
  await page.waitForLoadState('networkidle');
  for (let calm = 0, waited = 0; calm < 3 && waited < 15000; waited += 100) {
    await page.waitForTimeout(100);
    calm = (pending.get(page) || 0) === 0 ? calm + 1 : 0;
  }
}

// Whether the page reaches `url` (a glob or a regular expression).
const reaches = (page, url, timeout = 15000) => page.waitForURL(url, { timeout }).then(() => true, () => false);

// A dialog fades in for 220 ms: screenshots wait for it.
async function dialogShot(page, path) {
  await page.waitForTimeout(300);
  await page.screenshot({ path, fullPage: true });
}

async function noSideways(page, what) {
  const wide = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
  check(!wide, `${what}: the page does not scroll sideways`);
}

// A mouse drag: press, move past the slop, then to `to`.
async function mouseDrag(page, from, to) {
  const b = await from.boundingBox();
  const x = b.x + b.width / 2;
  const y = b.y + Math.min(b.height / 2, 24);
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y + 8, { steps: 2 });
  await page.mouse.move(to.x, to.y, { steps: 12 });
  await page.mouse.up();
}

// A real finger: it holds past HOLD (220 ms), then moves to `to`.
async function touchDrag(page, from, to) {
  const cdp = await page.context().newCDPSession(page);
  const touch = (type, points) => cdp.send('Input.dispatchTouchEvent', { type, touchPoints: points });
  const b = await from.boundingBox();
  const x = b.x + b.width / 2;
  const y = b.y + Math.min(b.height / 2, 24);
  await touch('touchStart', [{ x, y, id: 1 }]);
  await page.waitForTimeout(400);
  for (let i = 1; i <= 10; i += 1) {
    await touch('touchMove', [{ x: x + ((to.x - x) * i) / 10, y: y + ((to.y - y) * i) / 10, id: 1 }]);
  }
  await touch('touchEnd', []);
  await cdp.detach();
  await page.waitForTimeout(400);
}

async function boardSettled(page) {
  await until(page, () => !document.querySelector('.card.waiting') && !document.querySelector('.kanban.dragging'));
  await quiet(page);
}

// Drags the card `key` to the column `to`, the next one to the right. On a
// phone the card's column goes to the left edge first, so the next one
// peeks in at the right. The finger ends in that column short of the edge
// where a drag scrolls the board (EDGE, 48 px): a scroll there would snap
// the board to another column. If that part of the column is too narrow to
// aim at, the check says so instead of a drop in the wrong column.
async function dragCard(page, device, key, to) {
  const scrolled = () => page.$eval('.kanban', (board) => board.scrollLeft);
  const still = async () => {
    let last = await scrolled();
    for (let calm = 0; calm < 3;) {
      await page.waitForTimeout(100);
      const now = await scrolled();
      calm = now === last ? calm + 1 : 0;
      last = now;
    }
  };
  await still();
  await card(page, key).evaluate((el) => el.closest('.kcol').scrollIntoView({ inline: 'start', block: 'nearest', behavior: 'instant' }));
  await still();
  const t = await column(page, to).boundingBox();
  const kb = await page.locator('.kanban').boundingBox();
  const edge = kb.x + kb.width - 48;
  const target = { x: (t.x + Math.min(edge, t.x + t.width)) / 2, y: t.y + 90 };
  check(target.x > t.x + 2 && target.x < edge - 2, `${device}: the finger ends inside «${to}», short of the edge (${Math.round(t.x)} < ${Math.round(target.x)} < ${Math.round(edge)})`);
  if (device === 'phone') await touchDrag(page, card(page, key), target);
  else await mouseDrag(page, card(page, key), target);
  await boardSettled(page);
}

async function tab(page, name) {
  await page.locator('.ptabs a', { hasText: name }).click();
  await quiet(page);
}

// Opens a session from the sign-in screen.
async function signIn(page, T, username, password) {
  await page.goto(`${BASE}/login`);
  await page.getByLabel(T.username, { exact: true }).fill(username);
  await page.getByLabel(T.password, { exact: true }).fill(password);
  await page.getByRole('button', { name: T.enter, exact: true }).click();
  await page.waitForURL('**/projects', { timeout: 15000 });
  await quiet(page);
}

// What one page records: errors, among them anything the
// Content-Security-Policy refused (D61), and the writes the server refused.
function watch(page, errors, refused) {
  track(page);
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', (m) => { if (/Content Security Policy/.test(m.text())) errors.push(m.text()); });
  page.on('response', (r) => {
    const q = r.request();
    if (q.method() !== 'GET' && r.url().includes('/api/') && r.status() >= 300) {
      refused.push(`${q.method()} ${new URL(r.url()).pathname} ${r.status()}`);
    }
  });
}

async function walk(browser, pass) {
  const { lang, device, key } = pass;
  const T = TEXTS[lang];
  const tag = `${lang}-${device}`;
  const shot = (page, name) => page.screenshot({ path: `${OUT}/mvp-${tag}-${name}.png`, fullPage: true });
  const errors = [];
  const refused = [];
  const context = await browser.newContext(contextOptions(lang, device));
  const page = await context.newPage();
  watch(page, errors, refused);

  if (pass.found) {
    // Setting up the server: any address leads to «fundar» (E1-1, D36).
    await page.goto(`${BASE}/`);
    await page.waitForURL('**/setup', { timeout: 15000 });
    // The questions first (E11-4): a team, with notifications suggested.
    await noSideways(page, `${tag} questions`);
    await shot(page, '00-questions-use');
    await page.getByRole('button', { name: T.team }).click();
    const boxes = page.locator('.plugin input');
    await boxes.first().waitFor();
    check(same(await boxes.evaluateAll((all) => all.map((box) => [box.name, box.checked])),
      [['notifications', true], ['email', false], ['github', false], ['mcp', false], ['ai', false]]), `${tag}: a team gets notifications ticked`);
    await page.locator('.plugin input[name=github]').check();
    await noSideways(page, `${tag} plugins`);
    await shot(page, '00-questions-plugins');
    await page.getByRole('button', { name: T.goOn, exact: true }).click();
    await noSideways(page, `${tag} setup`);
    await page.getByLabel(T.orgName).fill('Taller Norte');
    await page.getByLabel(T.username, { exact: true }).fill('lucia.m');
    await page.getByLabel(T.email).fill('lucia@example.com');
    await page.getByLabel(T.password, { exact: true }).fill('Clave-segura-1');
    await shot(page, '01-setup');
    await page.getByRole('button', { name: T.found }).click();
    const founded = await reaches(page, '**/projects');
    await quiet(page);
    check(founded && await page.locator('header button:has(.av)').count() === 1, `${tag}: founding signs in and opens My projects`);
    // What was answered is in the page «Plugins» (E11-4).
    await page.locator('header').getByRole('link', { name: 'Plugins' }).click();
    await reaches(page, '**/plugins');
    await quiet(page);
    check(same(await page.locator('.plugin input:checked').evaluateAll((all) => all.map((box) => box.name)), ['notifications', 'github']),
      `${tag}: the plugins answered at the beginning were saved`);
    await shot(page, '00-plugins');
    // Signing out and in again (E1-3).
    await page.locator('header button:has(.av)').click();
    await page.getByRole('menuitem', { name: T.signOut }).click();
    const out = await reaches(page, '**/login');
    await quiet(page);
    check(out && await page.locator('#username').count() === 1, `${tag}: signing out leads to the sign-in screen`);
  }
  await signIn(page, T, 'lucia.m', 'Clave-segura-1');
  check(await page.evaluate(() => document.documentElement.lang) === lang, `${tag}: the interface speaks ${lang}`);
  await noSideways(page, `${tag} my projects`);
  await shot(page, '02-projects');

  // A project (E2-1): the key is suggested, and creating opens it.
  await page.getByRole('button', { name: T.createProject }).first().click();
  const create = page.locator('dialog[open]');
  await create.getByLabel(T.name, { exact: true }).fill(pass.project);
  check(await create.locator('#key').inputValue() === key, `${tag}: the key ${key} is suggested`);
  await dialogShot(page, `${OUT}/mvp-${tag}-03-create-project.png`);
  await create.getByRole('button', { name: T.createProject }).click();
  await page.waitForURL(/\/projects\/[0-9a-f-]{36}$/, { timeout: 15000 });
  const projectUrl = page.url();
  await page.waitForSelector('.kcol[data-status]', { timeout: 20000 });
  await quiet(page);
  const names = await page.$$eval('.kcol[data-status] h3', (hs) => hs.map((h) => h.textContent.trim()));
  check(same(names, [T.todo, T.doing, T.done]), `${tag}: the board has the Scrum statuses in ${lang} (${names})`);
  // My projects lists it and opens it (E2-2).
  await page.goto(`${BASE}/projects`);
  await quiet(page);
  await page.getByRole('link', { name: `${T.open} ${pass.project}` }).click();
  const opened = await reaches(page, projectUrl);
  await page.waitForSelector('.kcol[data-status]');
  check(opened && await page.locator('.kcol[data-status]').count() === 3, `${tag}: My projects opens ${key}`);

  // Issues from the board (E4-1).
  const keys = [1, 2, 3, 4].map((n) => `${key}-${n}`);
  for (const title of ['Publicar la aplicación', 'Revisar los textos', 'Preparar la demo', 'Escribir la ayuda']) {
    await page.getByRole('button', { name: T.newIssue }).click();
    await page.locator('dialog[open] #issue-title-input').fill(title);
    await page.locator('dialog[open] button[type=submit]').click();
    await page.waitForSelector('dialog[open]', { state: 'detached' });
  }
  await until(page, () => document.querySelectorAll('.card').length === 4);
  await quiet(page);
  check(same(await keysOf(page, T.todo), keys), `${tag}: four issues in «${T.todo}»`);
  await noSideways(page, `${tag} board`);
  await shot(page, '04-board-issues');

  // Two sprints (E6-1), with the suggested names.
  await tab(page, T.sprints);
  for (const [startDate, endDate] of [['2026-12-01', '2026-12-14'], ['2026-12-15', '2026-12-28']]) {
    await page.getByRole('button', { name: T.createSprint }).click();
    await page.locator('dialog[open] #sprint-start').fill(startDate);
    await page.locator('dialog[open] #sprint-end').fill(endDate);
    await page.locator('dialog[open] button[type=submit]').click();
    await page.waitForSelector('dialog[open]', { state: 'detached' });
    await quiet(page);
  }
  const sprint1 = `${key} Sprint 1`;
  const sprint2 = `${key} Sprint 2`;
  check(await page.locator('.sprint-card', { hasText: sprint1 }).count() === 1 && await page.locator('.sprint-card', { hasText: sprint2 }).count() === 1, `${tag}: «${sprint1}» and «${sprint2}» are listed`);
  await noSideways(page, `${tag} sprints`);

  // Planning two issues from the edit form (E4-2, E6-2).
  await tab(page, T.board);
  for (const issue of keys.slice(0, 2)) {
    await card(page, issue).click();
    await page.getByRole('button', { name: T.edit, exact: true }).click();
    await page.locator('#edit-sprint').selectOption({ label: sprint1 });
    await page.locator('dialog[open]').getByRole('button', { name: T.save, exact: true }).click();
    await quiet(page);
    check((await page.locator('.issue-panel .facts').innerText()).includes(sprint1), `${tag}: ${issue} is planned in «${sprint1}»`);
    await page.keyboard.press('Escape');
    await page.waitForSelector('dialog[open]', { state: 'detached' });
  }

  // Starting the sprint (E6-2).
  await tab(page, T.sprints);
  await page.locator('.sprint-card', { hasText: sprint1 }).getByRole('button', { name: T.start, exact: true }).click();
  await dialogShot(page, `${OUT}/mvp-${tag}-05-start.png`);
  await page.locator('dialog[open]').getByRole('button', { name: T.startSprint }).click();
  await page.waitForSelector('dialog[open]', { state: 'detached' });
  await quiet(page);

  // The board of the active sprint; the cards dragged (E5-4).
  await tab(page, T.board);
  check(await page.locator('.board-scope').count() === 1, `${tag}: the board offers the active sprint`);
  check(same(await keysOf(page, T.todo), keys.slice(0, 2)), `${tag}: the board shows the active sprint (${await keysOf(page, T.todo)})`);
  await dragCard(page, device, keys[0], T.doing);
  check(same(await keysOf(page, T.doing), [keys[0]]), `${tag}: ${keys[0]} dragged to «${T.doing}»`);
  await dragCard(page, device, keys[0], T.done);
  check(same(await keysOf(page, T.done), [keys[0]]), `${tag}: ${keys[0]} dragged to «${T.done}»`);

  if (pass.found) {
    // The team: a second person signs up with the team code (E1-2), joins
    // with the project code (E3-5) and drags a card.
    await page.goto(`${BASE}/organization`);
    await page.waitForSelector('.codebox .code-value');
    await quiet(page);
    const teamCode = (await page.locator('.codebox .code-value').first().innerText()).trim();
    await page.goto(`${projectUrl}/members`);
    await page.waitForSelector('.codebox .code-value');
    await quiet(page);
    const projectCode = (await page.locator('.codebox .code-value').first().innerText()).trim();
    const mate = await browser.newContext(contextOptions(lang, device));
    const other = await mate.newPage();
    watch(other, errors, refused);
    await other.goto(`${BASE}/register`);
    await other.getByLabel(T.teamCode).fill(teamCode.toLowerCase().replace(/-/g, ''));
    await other.getByLabel(T.username, { exact: true }).fill('mateo.r');
    await other.getByLabel(T.email).fill('mateo@example.com');
    await other.getByLabel(T.password, { exact: true }).fill('Clave-segura-2');
    await other.getByRole('button', { name: T.createAccount }).click();
    const signedUp = await reaches(other, '**/projects');
    await quiet(other);
    check(signedUp && await other.locator('header button:has(.av)').count() === 1, `${tag}: the second person signs up with the team code and is signed in`);
    await other.getByRole('button', { name: T.join }).first().click();
    await other.locator('dialog[open] #code').fill(projectCode);
    await other.locator('dialog[open]').getByRole('button', { name: T.joinButton, exact: true }).click();
    await other.waitForSelector('dialog[open]', { state: 'detached' });
    await quiet(other);
    await other.getByRole('link', { name: `${T.open} ${pass.project}` }).click();
    await other.waitForSelector('.card', { timeout: 15000 });
    await quiet(other);
    check(same(await keysOf(other, T.todo), [keys[1]]), `${tag}: the second person sees the active sprint`);
    await dragCard(other, device, keys[1], T.doing);
    check(same(await keysOf(other, T.doing), [keys[1]]), `${tag}: the second person drags ${keys[1]} to «${T.doing}»`);
    await mate.close();
    await page.goto(projectUrl);
    await page.waitForSelector('.card');
    await quiet(page);
  } else {
    await dragCard(page, device, keys[1], T.doing);
  }
  check(same(await keysOf(page, T.doing), [keys[1]]) && same(await keysOf(page, T.done), [keys[0]]), `${tag}: the board shows both moves`);
  await page.reload();
  await page.waitForSelector('.card');
  await quiet(page);
  check(same(await keysOf(page, T.done), [keys[0]]) && same(await keysOf(page, T.doing), [keys[1]]), `${tag}: the moves survive a reload`);
  await shot(page, '06-board-moved');

  // Ordering the backlog by dragging (E6-4).
  await tab(page, T.backlog);
  await page.waitForSelector('.backlog-section');
  const sections = () => page.$$eval('.backlog-section', (ss) => ss.map((s) => [...s.querySelectorAll('.backlog-row .key')].map((k) => k.textContent.trim())));
  check(same(await sections(), [keys.slice(0, 2), [], keys.slice(2)]), `${tag}: the backlog shows the active sprint, the planned one and the backlog (${JSON.stringify(await sections())})`);
  await row(page, keys[3]).evaluate((el) => el.scrollIntoView({ block: 'center', behavior: 'instant' }));
  await page.waitForTimeout(200);
  const above = await row(page, keys[2]).boundingBox();
  const grab = row(page, keys[3]).locator('.backlog-title');
  const aim = { x: above.x + 40, y: above.y + 4 };
  if (device === 'phone') await touchDrag(page, grab, aim);
  else await mouseDrag(page, grab, aim);
  await until(page, () => !document.querySelector('.backlog-row.waiting') && !document.querySelector('.backlog.dragging'));
  await quiet(page);
  const reordered = [keys[3], keys[2]];
  check(same((await sections())[2], reordered), `${tag}: dragging orders the backlog (${JSON.stringify(await sections())})`);
  await page.reload();
  await page.waitForSelector('.backlog-section');
  await quiet(page);
  check(same((await sections())[2], reordered), `${tag}: the order of the backlog survives a reload`);
  await noSideways(page, `${tag} backlog`);
  await shot(page, '07-backlog');

  // Closing the sprint: what is unfinished goes to the next one (E6-3).
  await tab(page, T.sprints);
  await page.locator('.sprint-card', { hasText: sprint1 }).getByRole('button', { name: T.close, exact: true }).click();
  const closing = page.locator('dialog[open]');
  await closing.locator('#sprint-close-to').selectOption({ label: sprint2 });
  await dialogShot(page, `${OUT}/mvp-${tag}-08-close.png`);
  await closing.getByRole('button', { name: T.closeSprint }).click();
  await page.waitForSelector('dialog[open]', { state: 'detached' });
  await quiet(page);
  check(await page.locator('.sprint-card', { hasText: sprint1 }).count() === 0, `${tag}: the closed sprint leaves the list`);
  // The server moves the unfinished issue an instant later (D56).
  await tab(page, T.backlog);
  let after = [];
  for (let i = 0; i < 20; i += 1) {
    await page.reload();
    await page.waitForSelector('.backlog-section');
    await quiet(page);
    after = await sections();
    if (same(after, [[keys[1]], reordered])) break;
    await page.waitForTimeout(300);
  }
  check(same(after, [[keys[1]], reordered]), `${tag}: ${keys[1]} waits in «${sprint2}» and ${keys[0]} stayed in the closed sprint (${JSON.stringify(after)})`);
  await shot(page, '09-backlog-closed');
  // The board shows no issue of a closed sprint (D58).
  await tab(page, T.board);
  check(await page.locator('.board-scope').count() === 0, `${tag}: without an active sprint there is nothing to choose`);
  const board = [await keysOf(page, T.todo), await keysOf(page, T.doing), await keysOf(page, T.done)];
  check(same(board, [reordered, [keys[1]], []]), `${tag}: the board leaves out ${keys[0]}, in the closed sprint (${JSON.stringify(board)})`);
  await noSideways(page, `${tag} board after closing`);
  await shot(page, '10-board-closed');

  check(errors.length === 0, `${tag}: no page errors (${errors.join(' | ')})`);
  check(refused.length === 0, `${tag}: the server refused no write (${refused.join(', ')})`);
  await context.close();
}

(async () => {
  const browser = await chromium.launch();
  for (const pass of PASSES) {
    await walk(browser, pass);
  }
  await browser.close();
  if (failures.length) {
    console.log(`\n${failures.length} failed`);
    process.exit(1);
  }
  console.log('\nall passed');
})().catch((error) => {
  console.error(error);
  process.exit(1);
});
