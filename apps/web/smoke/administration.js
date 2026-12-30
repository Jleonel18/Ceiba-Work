// Browser smoke test of administering any project of the organization
// (E3-4, D104), on the mounted page against the real server, at the width of
// a computer (1280 × 800) and of a phone (390 × 844).
//
// A member creates two projects and never sees the section. The owner sees
// both under «Organización» without being in them, with who their admins
// are; opening one before entering says it cannot be found. By keyboard, the
// owner asks to administer one: Escape changes nothing and gives the focus
// back; confirming makes them its admin beside the one it had, the focus
// goes to «Abrir» and the project opens. Its activity says who entered. On
// the phone the controls are at least 44 px high and the page never scrolls
// sideways.
//
// Needs a server on a new, empty database, serving the built interface:
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
//   node apps/web/smoke/administration.js <folder for the screenshots>
//
// It founds the organization itself, so it runs once per database.
//
// The stories it walks, read by `apps/web/tests/mvp_traceability.rs` (D58):
// Covers: E3-4
const { chromium } = require('playwright');

const BASE = 'http://127.0.0.1:8080';
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };
const PASSWORD = 'Clave-segura-1';

const section = (page) => page.locator('.org-projects');
const row = (page, key) => section(page).locator('tbody tr', { has: page.locator(`th.key:text-is("${key}")`) });
const seen = (locator) => locator.waitFor({ timeout: 10000 }).then(() => true, () => false);
const focused = (page) => page.evaluate(() => {
  const el = document.activeElement;
  return el?.getAttribute('aria-label') || el?.textContent.trim() || '';
});

async function noPageScroll(page, tag, where) {
  const wide = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
  check(!wide, `${tag}: the page does not scroll sideways ${where}`);
}

async function checkTargets(page, tag, selector) {
  const small = await page.$$eval(selector, (controls) => controls
    .map((el) => ({ what: el.className || el.textContent.trim(), height: el.getBoundingClientRect().height }))
    .filter(({ height }) => height < 43.5)
    .map(({ what, height }) => `${what} ${Math.round(height)}`));
  check(small.length === 0, `${tag}: ${selector} at least 44 px high (${small.join(', ')})`);
}

(async () => {
  const browser = await chromium.launch();
  const api = await browser.newContext();
  let r = await api.request.post(`${BASE}/api/v1/organizations`, { data: {
    organization_name: 'Taller Norte', username: 'lucia.m', email: 'lucia.m@example.com', password: PASSWORD,
  } });
  check(r.status() === 201, `found the organization (${r.status()})`);
  const org = (await r.json()).organization_id;

  for (const [tag, options, web, app] of [
    ['computer', { viewport: { width: 1280, height: 800 }, locale: 'es-ES' }, 'WEB', 'APP'],
    ['phone', { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, locale: 'es-ES' }, 'TIENDA', 'MOVIL'],
  ]) {
    const errors = [];
    const contexts = [];
    const signedIn = async (username) => {
      const context = await browser.newContext(options);
      contexts.push(context);
      const response = await context.request.post(`${BASE}/api/v1/sessions`, { data: { username, password: PASSWORD } });
      check(response.ok(), `${tag}: ${username} signs in (${response.status()})`);
      const page = await context.newPage();
      page.on('pageerror', (e) => errors.push(e.message));
      page.on('console', (m) => { if (/Content Security Policy/.test(m.text())) errors.push(m.text()); });
      return page;
    };

    const owner = await signedIn('lucia.m');
    r = await owner.context().request.get(`${BASE}/api/v1/organizations/${org}/team-code`);
    const { team_code } = await r.json();
    const member = `ana.${tag}`;
    r = await api.request.post(`${BASE}/api/v1/accounts`, { data: {
      team_code, username: member, email: `${member}@example.com`, password: PASSWORD,
    } });
    check(r.status() === 201, `${tag}: ${member} signs up (${r.status()})`);

    const ana = await signedIn(member);
    const ids = {};
    for (const [key, name] of [[web, `Sitio ${tag}`], [app, `Aplicación con un nombre largo ${tag}`]]) {
      r = await ana.context().request.post(`${BASE}/api/v1/organizations/${org}/projects`, { data: { name, key, template: 'kanban' } });
      check(r.status() === 201, `${tag}: ${member} creates ${key} (${r.status()})`);
      ids[key] = (await r.json()).project_id;
    }
    await ana.goto(`${BASE}/organization`);
    await ana.waitForSelector('tbody tr');
    await ana.waitForLoadState('networkidle');
    check(await section(ana).count() === 0, `${tag}: a member does not see the section`);

    // The owner sees them from outside.
    await owner.goto(`${BASE}/projects/${ids[web]}`);
    check(await seen(owner.getByText('No encontramos este proyecto.')), `${tag}: the owner cannot open ${web} without entering`);
    await owner.goto(`${BASE}/organization`);
    check(await seen(row(owner, web).filter({ hasText: member })), `${tag}: ${web} is listed with its admin`);
    check(await seen(row(owner, web).getByRole('button', { name: `Administrar Sitio ${tag}`, exact: true })), `${tag}: and offers «Administrar»`);
    await owner.screenshot({ path: `${OUT}/${tag}-administration-list.png`, fullPage: true });
    await noPageScroll(owner, tag, 'with the projects');

    // By keyboard: Escape changes nothing.
    await row(owner, web).getByRole('button').focus();
    await owner.keyboard.press('Enter');
    await owner.waitForSelector('dialog[open] button[type=submit]');
    const said = await owner.evaluate(() => {
      const open = document.querySelector('dialog[open]');
      const text = (attribute) => document.getElementById(open.getAttribute(attribute))?.textContent.trim() || '';
      return { title: text('aria-labelledby'), lead: text('aria-describedby') };
    });
    check(said.title === `Administrar Sitio ${tag}`, `${tag}: the dialog names the project (${said.title})`);
    check(said.lead.includes('Sus miembros te verán'), `${tag}: and warns that its members will see it`);
    if (tag === 'phone') {
      await checkTargets(owner, tag, 'dialog[open] button');
      await checkTargets(owner, tag, '.org-projects .act button, .org-projects .act a');
    }
    await owner.screenshot({ path: `${OUT}/${tag}-administration-dialog.png` });
    await owner.keyboard.press('Escape');
    await owner.waitForSelector('dialog[open]', { state: 'detached' });
    check(await focused(owner) === `Administrar Sitio ${tag}`, `${tag}: Escape gives the focus back (${await focused(owner)})`);
    check(await row(owner, web).getByRole('button').count() === 1, `${tag}: and changes nothing`);

    // Confirming makes them its admin.
    await owner.keyboard.press('Enter');
    await owner.locator('dialog[open] button[type=submit]').click();
    check(await seen(section(owner).locator('.status', { hasText: `Ya eres admin de Sitio ${tag}.` })), `${tag}: the page says it`);
    const open = row(owner, web).getByRole('link', { name: `Abrir Sitio ${tag}`, exact: true });
    check(await seen(open), `${tag}: ${web} offers «Abrir»`);
    await owner.waitForTimeout(200);
    check(await focused(owner) === `Abrir Sitio ${tag}`, `${tag}: which has the focus (${await focused(owner)})`);
    check(await seen(row(owner, web).filter({ hasText: `${member}, lucia.m` })), `${tag}: beside the admin it had`);
    check(await row(owner, app).getByRole('button').count() === 1, `${tag}: ${app} still offers «Administrar»`);
    await owner.screenshot({ path: `${OUT}/${tag}-administration-done.png`, fullPage: true });
    await open.click();
    await owner.waitForURL(`**/projects/${ids[web]}**`);
    check(await seen(owner.getByRole('heading', { name: `Sitio ${tag}` }).first()), `${tag}: and the project opens`);
    await owner.goto(`${BASE}/projects/${ids[web]}/activity`);
    check(await seen(owner.getByText(/se unió al proyecto como Admin/).first()), `${tag}: its activity says who entered`);
    await owner.screenshot({ path: `${OUT}/${tag}-administration-activity.png` });

    check(errors.length === 0, `${tag}: no errors on the page (${errors.join('; ')})`);
    for (const context of contexts) await context.close();
  }
  await browser.close();
  console.log(failures.length ? `${failures.length} failed` : 'all passed');
  process.exit(failures.length ? 1 : 0);
})().catch((error) => { console.error(error); process.exit(1); });
