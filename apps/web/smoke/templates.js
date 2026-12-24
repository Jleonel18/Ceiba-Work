// Browser smoke test of the templates of a project (E2-7, D83), on the
// mounted page against the real server, at the width of a computer
// (1280 × 800) and of a phone (390 × 844).
//
// It checks what the scenarios of `ceiba-ui` cannot: that the dialog offers
// the three with Scrum chosen, that the arrows of the keyboard and a click
// choose another, that it fits without scrolling sideways, that the board of
// the new project has the columns the dialog announced, in Spanish and in
// English, and that a new issue starts in the first one.
//
// Needs a server on a new, empty database, serving the built interface:
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
//   node apps/web/smoke/templates.js <folder for the screenshots>
//
// It founds the organization itself, so it runs once per database.
//
// The stories it walks, read by `apps/web/tests/mvp_traceability.rs` (D58):
// Covers: E2-7
const { chromium } = require('playwright');

const BASE = process.env.CEIBA_SMOKE_BASE || 'http://127.0.0.1:8080';
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

const TOUR = [
  {
    tag: 'computer', locale: 'es-ES', viewport: { width: 1280, height: 800 },
    create: 'Crear proyecto', names: ['Scrum', 'Kanban', 'Seguimiento de errores'],
    projects: [
      { key: 'KAN', choose: 'keyboard', option: 1, columns: ['Pendiente', 'Listo para empezar', 'En curso', 'En revisión', 'Hecho'] },
      { key: 'ERR', choose: 'click', option: 2, columns: ['Nuevo', 'Confirmado', 'En curso', 'Por verificar', 'Resuelto', 'Descartado'] },
    ],
  },
  {
    tag: 'phone', locale: 'en-US', viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true,
    create: 'Create project', names: ['Scrum', 'Kanban', 'Bug tracking'],
    projects: [
      { key: 'KANB', choose: 'click', option: 1, columns: ['Pending', 'Ready to start', 'In progress', 'In review', 'Done'] },
      { key: 'BUG', choose: 'click', option: 2, columns: ['New', 'Confirmed', 'In progress', 'To verify', 'Resolved', 'Discarded'] },
    ],
  },
];

(async () => {
  const browser = await chromium.launch();
  const api = await browser.newContext();
  let r = await api.request.post(`${BASE}/api/v1/organizations`, { data: {
    organization_name: 'Taller Norte', username: 'lucia.m', email: 'lucia@example.com', password: 'Clave-segura-1',
  } });
  check(r.status() === 201, `found the organization (${r.status()})`);
  const org = (await r.json()).organization_id;

  for (const { tag, create, names, projects, ...device } of TOUR) {
    const context = await browser.newContext(device);
    r = await context.request.post(`${BASE}/api/v1/sessions`, { data: { username: 'lucia.m', password: 'Clave-segura-1' } });
    check(r.ok(), `${tag}: sign in (${r.status()})`);
    const page = await context.newPage();
    const errors = [];
    page.on('pageerror', (error) => errors.push(String(error)));
    for (const { key, choose, option, columns } of projects) {
      await page.goto(`${BASE}/projects`);
      await page.getByRole('button', { name: create }).first().click();
      const dialog = page.locator('dialog[open]');
      const radios = dialog.getByRole('radio');
      check(same(await dialog.locator('.choice b').allInnerTexts(), names), `${tag}: the dialog offers the three templates`);
      check(await radios.nth(0).isChecked(), `${tag}: Scrum comes chosen`);
      await dialog.locator('#name').fill(`Soporte ${key}`);
      await dialog.locator('#key').fill(key);
      if (choose === 'keyboard') {
        await radios.nth(0).focus();
        for (let i = 0; i < option; i += 1) await page.keyboard.press('ArrowDown');
      } else {
        await dialog.locator('.choice').nth(option).click();
      }
      check(await radios.nth(option).isChecked(), `${tag}: ${names[option]} chosen (${choose})`);
      const announced = (await dialog.locator('.choice').nth(option).innerText()).toLowerCase();
      check(columns.every((name) => announced.includes(name.toLowerCase())), `${tag}: the option names its columns (${announced})`);
      check(await page.evaluate(() => {
        const open = document.querySelector('dialog[open]');
        return document.documentElement.scrollWidth <= innerWidth && open.scrollWidth <= open.clientWidth;
      }), `${tag}: nothing scrolls sideways`);
      const borders = () => dialog.locator('.choice').evaluateAll((all) => all.map((one) => getComputedStyle(one).boxShadow));
      await page.mouse.move(0, 0);
      await page.waitForTimeout(400);
      const drawn = await borders();
      check(drawn.every((border, i) => i === option || border !== drawn[option]), `${tag}: only the chosen one has the strong border`);
      await page.screenshot({ path: `${OUT}/templates-${tag}-${key}.png` });
      await dialog.locator('button[type=submit]').click();
      await page.waitForURL(/\/projects\/[0-9a-f-]+$/);
      const project = page.url().split('/').pop();
      await page.locator('.kcol').nth(columns.length - 1).waitFor();
      const base = `${BASE}/api/v1/organizations/${org}/projects/${project}`;
      const workflow = await (await context.request.get(`${base}/workflow`)).json();
      check(same(workflow.statuses.map((status) => status.name), columns), `${tag}: ${key} has the columns announced`);
      const text = await page.locator('body').innerText();
      check(columns.every((name) => text.toLowerCase().includes(name.toLowerCase())), `${tag}: the board shows them`);
      check(text.includes(names[option]), `${tag}: the header says ${names[option]}`);
      r = await context.request.post(`${base}/issues`, { data: { type: 'bug', title: 'No abre' } });
      const issue = await r.json();
      check(r.status() === 201 && issue.status_id === workflow.statuses[0].status_id, `${tag}: a new issue starts in ${columns[0]}`);
      await page.screenshot({ path: `${OUT}/templates-${tag}-${key}-board.png` });
    }
    check(errors.length === 0, `${tag}: no errors in the page (${errors})`);
    await context.close();
  }
  await browser.close();
  console.log(failures.length ? `\n${failures.length} FAILED` : '\nall ok');
  process.exit(failures.length ? 1 : 0);
})().catch((error) => { console.error(error); process.exit(1); });
