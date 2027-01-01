// Browser smoke test of leaving the organization (E18-9, D109), on the
// mounted page against the real server, at the width of a computer
// (1280 × 800) and of a phone (390 × 844).
//
// The owner finds why they cannot leave; anyone else, the button. The window
// names the projects that pass to the owner and warns about the password.
// Whoever had no other organization ends on a screen to enter one, and comes
// back with the team code; whoever had another sees it open, with a notice,
// also in the other tab. The owner finds who left in «Salieron», without the
// email, keeps them from coming back and is offered a new team code. On the
// phone the controls are at least 44 px high and the page never scrolls
// sideways.
//
// Needs a server on a new, empty PostgreSQL database, serving the built
// interface:
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
//   node apps/web/smoke/leave-organization.js <folder for the screenshots>
//
// It founds the organization itself, so it runs once per database.
//
// Covers: E18-9
const { chromium } = require('playwright');

const BASE = process.env.CEIBA_SMOKE_BASE || 'http://127.0.0.1:8080';
const API = `${BASE}/api/v1`;
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };
const PASSWORD = 'Clave-segura-1';

const seen = (locator) => locator.first().waitFor({ timeout: 20000 }).then(() => true, () => false);
const LEAVE = { name: 'Salir de la organización' };
const button = (page) => page.locator('section.leave').getByRole('button', LEAVE);
const dialog = (page) => page.locator('dialog[open]');

async function noSideways(page, what) {
  const wide = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
  check(!wide, `${what}: the page does not scroll sideways`);
}

async function targets(page, tag, selector) {
  if (tag !== 'phone') return;
  const small = await page.$$eval(selector, (all) => all
    .filter((el) => el.getBoundingClientRect().height < 43.5).map((el) => el.textContent.trim()));
  check(small.length === 0, `${tag}: ${selector} at least 44 px high (${small.join(', ')})`);
}

(async () => {
  const browser = await chromium.launch();
  const owner = await browser.newContext();
  let r = await owner.request.post(`${API}/organizations`, { data: {
    organization_name: 'Taller Norte', username: 'lucia.m', email: 'lucia.m@example.com', password: PASSWORD,
  } });
  check(r.status() === 201, `found the organization (${r.status()})`);
  const { organization_id: id } = await r.json();
  await owner.request.post(`${API}/sessions`, { data: { username: 'lucia.m', password: PASSWORD } });
  const { team_code } = await (await owner.request.get(`${API}/organizations/${id}/team-code`)).json();

  for (const [tag, options] of [
    ['computer', { viewport: { width: 1280, height: 800 }, locale: 'es-ES', deviceScaleFactor: 2 }],
    ['phone', { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, locale: 'es-ES', deviceScaleFactor: 2 }],
  ]) {
    const errors = [];
    const contexts = [];
    const open = async (context, path) => {
      const page = await context.newPage();
      page.on('pageerror', (e) => errors.push(e.message));
      page.on('console', (m) => { if (/Content Security Policy/.test(m.text())) errors.push(m.text()); });
      await page.goto(`${BASE}${path}`);
      return page;
    };
    const signedIn = async (username, signUp) => {
      const context = await browser.newContext(options);
      contexts.push(context);
      if (signUp) {
        const up = await context.request.post(`${API}/accounts`, { data: { team_code, username, email: `${username}@example.com`, password: PASSWORD } });
        check(up.status() === 201, `${username} signs up (${up.status()})`);
      }
      await context.request.post(`${API}/sessions`, { data: { username, password: PASSWORD } });
      return context;
    };
    const pedro = `pedro.${tag}`;
    const marta = `marta.${tag}`;
    const key = tag === 'phone' ? 'TEL' : 'COM';

    // Pedro is the only admin of a project and has no other organization.
    const pedros = await signedIn(pedro, true);
    r = await pedros.request.post(`${API}/organizations/${id}/projects`, { data: { name: 'Página del taller', key, template: 'scrum' } });
    check(r.status() === 201, `${tag}: ${pedro} creates a project (${r.status()})`);
    const page = await open(pedros, '/organization');
    check(await seen(button(page)), `${tag}: a member finds the button`);
    await targets(page, tag, 'section.leave button');
    await noSideways(page, `${tag}, the page`);
    await button(page).scrollIntoViewIfNeeded();
    await page.screenshot({ path: `${OUT}/${tag}-leave-page.png` });
    await button(page).focus();
    await page.keyboard.press('Enter');
    check(await seen(dialog(page).getByText('Página del taller')), `${tag}: the window names the project that passes to the owner`);
    check(await seen(dialog(page).getByText('no tienes otra organización')), `${tag}: and warns about the password`);
    await targets(page, tag, 'dialog[open] button');
    await noSideways(page, `${tag}, with the window`);
    await page.screenshot({ path: `${OUT}/${tag}-leave-window.png` });
    await page.keyboard.press('Escape');
    await dialog(page).waitFor({ state: 'detached' });
    const focused = await page.evaluate(() => document.activeElement?.textContent.trim());
    check(focused === LEAVE.name, `${tag}: Escape gives the focus back (${focused})`);
    await page.keyboard.press('Enter');
    await seen(dialog(page).getByText('Página del taller'));
    await dialog(page).getByRole('button', LEAVE).click();
    check(await seen(page.getByRole('heading', { name: 'Saliste de Taller Norte.' })), `${tag}: the screen says they left`);
    check(await page.getByText('Ya no perteneces').count() === 0, `${tag}: and nothing about an expulsion`);
    await targets(page, tag, 'main.out .btn');
    await noSideways(page, `${tag}, outside`);
    await page.screenshot({ path: `${OUT}/${tag}-leave-out.png` });
    await page.reload();
    check(await seen(page.getByText('No perteneces a ninguna organización.')), `${tag}: after reloading they can still enter one`);

    // The owner.
    const lucia = await open(await signedIn('lucia.m', false), '/organization');
    check(await seen(lucia.getByText('Como owner, no puedes salir todavía.')), `${tag}: the owner finds why they cannot leave`);
    check(await button(lucia).count() === 0, `${tag}: and no button`);
    await lucia.locator('section.leave').scrollIntoViewIfNeeded();
    await noSideways(lucia, `${tag}, the owner's page`);
    await lucia.screenshot({ path: `${OUT}/${tag}-leave-owner.png` });
    const project = lucia.locator('.org-projects tr', { hasText: key });
    check(await seen(project.getByText('Abrir')), `${tag}: the owner is an admin of the project now`);
    check(await lucia.locator('th.name', { hasText: pedro }).count() === 0, `${tag}: who left is not in the list`);
    await lucia.getByRole('button', { name: /^Salieron/ }).click();
    const row = lucia.locator('tr', { hasText: pedro });
    check(await seen(row.getByText('Salió')), `${tag}: they are in «Salieron»`);
    check(!(await lucia.content()).includes(`${pedro}@example.com`), `${tag}: without the email`);
    await row.getByRole('button', { name: /^Acciones de/ }).click();
    const items = lucia.locator('.menu.row [role=menuitem]');
    check((await items.allTextContents()).map((text) => text.trim()).join() === 'Impedir que vuelva', `${tag}: where only keeping them out is offered`);
    await targets(lucia, tag, '.menu.row [role=menuitem]');
    await noSideways(lucia, `${tag}, «Salieron»`);
    await lucia.screenshot({ path: `${OUT}/${tag}-leave-list.png` });

    // Back with the code, as a member, without the project.
    await page.getByRole('button', { name: 'Unirse a otra organización' }).click();
    await dialog(page).locator('input').fill(team_code);
    await page.keyboard.press('Enter');
    check(await seen(page.locator('.who')), `${tag}: they come back with the code`);
    const mine = await (await pedros.request.get(`${API}/organizations/${id}/projects`)).json();
    check(mine.projects.length === 0, `${tag}: without the project`);
    r = await pedros.request.post(`${API}/organizations/${id}/departure`);
    check(r.status() === 204, `${tag}: and leave again (${r.status()})`);

    await items.click();
    check(await seen(dialog(lucia).getByText(`Impedir que ${pedro} vuelva`)), `${tag}: the window to keep them out`);
    await targets(lucia, tag, 'dialog[open] button');
    await lucia.screenshot({ path: `${OUT}/${tag}-leave-keep-out.png` });
    await dialog(lucia).getByRole('button', { name: 'Impedir que vuelva' }).click();
    const notice = lucia.locator('.notice', { hasText: `${pedro} ya no puede entrar en Taller Norte.` });
    check(await seen(notice), `${tag}: a notice says so`);
    await notice.scrollIntoViewIfNeeded();
    await targets(lucia, tag, '.notice-acts button');
    await noSideways(lucia, `${tag}, with the notice`);
    await lucia.screenshot({ path: `${OUT}/${tag}-leave-new-code.png` });
    await notice.getByRole('button', { name: 'Regenerar el código del equipo' }).click();
    check(await seen(dialog(lucia).getByText('Regenerar', { exact: true })), `${tag}: it opens the window of the team code`);
    await lucia.keyboard.press('Escape');
    r = await pedros.request.post(`${API}/organizations/join`, { data: { team_code } });
    check(r.status() === 403, `${tag}: the code no longer lets them in (${r.status()})`);

    // Marta has another organization, and two tabs.
    const martas = await signedIn(marta, true);
    r = await martas.request.post(`${API}/account/organizations`, { data: { organization_name: `Estudio ${tag}` } });
    check(r.status() === 201, `${tag}: ${marta} founds her own (${r.status()})`);
    const choose = async (tab) => {
      await tab.locator('.who').click();
      const item = tab.getByRole('menuitemradio', { name: /Taller Norte/ });
      if (await seen(item)) await item.click();
      await tab.locator('.who .label', { hasText: 'Taller Norte' }).waitFor({ state: 'attached' });
    };
    const one = await open(martas, '/projects');
    await choose(one);
    const two = await open(martas, '/projects');
    await two.locator('.who .label', { hasText: 'Taller Norte' }).waitFor({ state: 'attached' });
    await one.goto(`${BASE}/organization`);
    await button(one).click();
    await dialog(one).getByText('Para volver necesitarás el código').waitFor();
    check(await dialog(one).getByText('no tienes otra organización').count() === 0, `${tag}: with another, no warning about the password`);
    await dialog(one).getByRole('button', LEAVE).click();
    check(await seen(one.getByText('Saliste de Taller Norte.')), `${tag}: a notice says which one they left`);
    check(await seen(one.locator('.who .label', { hasText: `Estudio ${tag}` })) || tag === 'phone', `${tag}: and the other one is open`);
    await noSideways(one, `${tag}, in the other organization`);
    await one.screenshot({ path: `${OUT}/${tag}-leave-other.png` });
    await two.locator('.who').click();
    check(await seen(two.getByText('Saliste de Taller Norte.')), `${tag}: the other tab says it too`);

    check(errors.length === 0, `${tag}: no errors on the page (${errors.join('; ')})`);
    for (const context of contexts) await context.close();
  }
  await browser.close();
  console.log(failures.length ? `${failures.length} failed` : 'all passed');
  process.exit(failures.length ? 1 : 0);
})().catch((error) => { console.error(error); process.exit(1); });
