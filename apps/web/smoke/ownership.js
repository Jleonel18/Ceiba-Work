// Browser smoke test of transferring the ownership (E18-5, D102), on the
// mounted page against the real server, at the width of a computer
// (1280 × 800) and of a phone (390 × 844).
//
// The owner offers it from the menu of a row, by keyboard: the dialog says
// what the new owner will be able to do and Escape gives the focus back.
// While it is pending the owner sees until when and cancels it, and nobody
// else is told. Offered again, the person rejects it in «Mis proyectos»; the
// third time they accept it there, and the page of the previous owner, still
// open, is refused and refreshed as an admin's. On the phone the controls are
// at least 44 px high and the page never scrolls sideways.
//
// Needs a server on a new, empty database, serving the built interface:
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
//   node apps/web/smoke/ownership.js <folder for the screenshots>
//
// It founds the organization itself, so it runs once per database. It sends
// 11 requests without a session from one address, under the 20 a minute the
// server allows (D28).
//
// The stories it walks, read by `apps/web/tests/mvp_traceability.rs` (D58):
// Covers: E18-5
const { chromium } = require('playwright');

const BASE = 'http://127.0.0.1:8080';
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };
const PASSWORD = 'Clave-segura-1';

const dialog = (page) => page.locator('dialog[open]');
const pending = (page) => page.locator('.status.ownership .notice', { has: page.locator('.notice-acts') });
const row = (page, username) => page.locator('tbody tr', { has: page.locator(`th.name:text("${username}")`) });
const more = (page, username) => page.getByRole('button', { name: `Acciones de ${username}`, exact: true });
const focused = (page) => page.evaluate(() => {
  const el = document.activeElement;
  return el?.getAttribute('aria-label') || el?.textContent.trim() || '';
});

async function noPageScroll(page, tag, where) {
  const wide = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
  check(!wide, `${tag}: the page does not scroll sideways ${where}`);
}

// What is meant for a finger is at least 44 px high.
async function checkTargets(page, tag, selector, where) {
  const small = await page.$$eval(selector, (controls) => controls
    .map((el) => ({ what: el.id || el.className || el.textContent.trim(), height: el.getBoundingClientRect().height }))
    .filter(({ height }) => height < 43.5)
    .map(({ what, height }) => `${what} ${Math.round(height)}`));
  check(small.length === 0, `${tag}: ${where} at least 44 px high (${small.join(', ')})`);
}

// The dialog is named by its title and described by its explanation.
async function checkDialog(page, tag, title, lead, button) {
  await page.waitForSelector('dialog[open] button[type=submit]');
  const said = await page.evaluate(() => {
    const open = document.querySelector('dialog[open]');
    const text = (attribute) => document.getElementById(open.getAttribute(attribute))?.textContent.trim() || '';
    return { title: text('aria-labelledby'), lead: text('aria-describedby') };
  });
  check(said.title === title, `${tag}: the dialog is named «${title}» (${said.title})`);
  check(said.lead.includes(lead), `${tag}: and says what changes (${said.lead})`);
  const label = (await dialog(page).locator('button[type=submit]').innerText()).trim();
  check(label === button, `${tag}: its main button says «${button}» (${label})`);
  if (tag === 'phone') await checkTargets(page, tag, 'dialog[open] button', `the controls of «${title}» are`);
  await noPageScroll(page, tag, `with «${title}» open`);
}

async function confirm(page) {
  await dialog(page).locator('button[type=submit]').click();
  await page.waitForSelector('dialog[open]', { state: 'detached' });
  await page.waitForLoadState('networkidle');
}

async function says(page, tag, words) {
  const found = await page.locator('.status', { hasText: words }).waitFor({ timeout: 10000 }).then(() => true, () => false);
  check(found, `${tag}: the page says «${words}»`);
}

async function open(page, path) {
  await page.goto(`${BASE}${path}`);
  await page.waitForSelector('main h1');
  await page.waitForLoadState('networkidle');
}

async function offer(page, username) {
  await more(page, username).click();
  await page.getByRole('menuitem', { name: 'Transferir la propiedad', exact: true }).click();
  await confirm(page);
  await pending(page).waitFor();
}

(async () => {
  const browser = await chromium.launch();

  const api = await browser.newContext();
  let r = await api.request.post(`${BASE}/api/v1/organizations`, { data: {
    organization_name: 'Taller Norte', username: 'lucia.m', email: 'lucia.m@example.com', password: PASSWORD,
  } });
  check(r.status() === 201, `found the organization (${r.status()})`);
  const org = (await r.json()).organization_id;

  // The ownership goes from one pass to the next.
  let from = 'lucia.m';
  for (const [tag, options] of [
    ['computer', { viewport: { width: 1280, height: 800 }, locale: 'es-ES' }],
    ['phone', { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, locale: 'es-ES' }],
  ]) {
    const errors = [];
    const contexts = [];
    // A browser of its own for one person, signed in.
    const signedIn = async (username) => {
      const context = await browser.newContext(options);
      contexts.push(context);
      const response = await context.request.post(`${BASE}/api/v1/sessions`, { data: { username, password: PASSWORD } });
      check(response.status() === 201 || response.status() === 200, `${tag}: ${username} signs in (${response.status()})`);
      const page = await context.newPage();
      page.on('pageerror', (e) => errors.push(e.message));
      // Anything the Content-Security-Policy refused (D61).
      page.on('console', (m) => { if (/Content Security Policy/.test(m.text())) errors.push(m.text()); });
      return page;
    };

    const owner = await signedIn(from);
    r = await owner.context().request.get(`${BASE}/api/v1/organizations/${org}/team-code`);
    const teamCode = (await r.json()).team_code;
    const to = tag === 'computer' ? 'ana.pc' : 'ana.movil';
    const other = tag === 'computer' ? 'beto.pc' : 'beto.movil';
    for (const username of [to, other]) {
      r = await api.request.post(`${BASE}/api/v1/accounts`, { data: {
        team_code: teamCode, username, email: `${username}@example.com`, password: PASSWORD,
      } });
      check(r.status() === 201, `${tag}: ${username} signs up with the team code (${r.status()})`);
    }

    // The owner offers it, by keyboard.
    await open(owner, '/organization');
    await more(owner, to).focus();
    await owner.keyboard.press('Enter');
    await owner.waitForSelector('.menu.row [role=menuitem]:focus');
    await owner.keyboard.press('ArrowDown');
    await owner.keyboard.press('ArrowDown');
    check(await focused(owner) === 'Transferir la propiedad', `${tag}: the arrow moves to «Transferir la propiedad»`);
    await owner.screenshot({ path: `${OUT}/${tag}-ownership-menu.png` });
    await owner.keyboard.press('Enter');
    await checkDialog(owner, tag, `Transferir la propiedad a ${to}`, 'Podrá quitarte como admin o expulsarte', 'Transferir la propiedad');
    await owner.screenshot({ path: `${OUT}/${tag}-ownership-offer.png` });
    await owner.keyboard.press('Escape');
    await owner.waitForSelector('dialog[open]', { state: 'detached' });
    check(await focused(owner) === `Acciones de ${to}`, `${tag}: Escape on the dialog gives the focus back to the row`);
    check(await pending(owner).count() === 0, `${tag}: and offers nothing`);
    await offer(owner, to);
    await says(owner, tag, `Ofreciste la propiedad a ${to}.`);
    check(/Vence: \d{1,2} \S+ \d{4}, \d{1,2}:\d{2}\./.test(await pending(owner).innerText()), `${tag}: and until when (${await pending(owner).innerText()})`);
    await more(owner, other).click();
    check(await owner.getByRole('menuitem', { name: 'Transferir la propiedad' }).count() === 0, `${tag}: nobody else is offered it meanwhile`);
    await owner.keyboard.press('Escape');
    if (tag === 'phone') await checkTargets(owner, tag, '.notice-acts button', 'the actions of the pending transfer are');
    await noPageScroll(owner, tag, 'with the transfer pending');
    await owner.screenshot({ path: `${OUT}/${tag}-ownership-pending.png`, fullPage: true });

    // Nobody else is told.
    const beto = await signedIn(other);
    await open(beto, '/organization');
    check(await beto.locator('.status.ownership .notice').count() === 0, `${tag}: ${other} is not told`);

    // The owner cancels it.
    await owner.getByRole('button', { name: 'Cancelar la transferencia', exact: true }).click();
    await says(owner, tag, 'Cancelaste la transferencia.');
    check(await pending(owner).count() === 0, `${tag}: and it is gone`);

    // Offered while the page cannot read it back: it says so, and retries.
    await owner.route('**/ownership-transfer', (route) => (route.request().method() === 'GET' ? route.abort() : route.continue()));
    await offer(owner, to);
    await says(owner, tag, `Ofreciste la propiedad a ${to}.`);
    const retry = owner.getByRole('button', { name: 'Reintentar', exact: true });
    check(await retry.count() === 1, `${tag}: an offer that could not be loaded can be asked for again`);
    if (tag === 'phone') await checkTargets(owner, tag, '.notice-acts button', '«Reintentar» is');
    await noPageScroll(owner, tag, 'with an offer that could not be loaded');
    await owner.screenshot({ path: `${OUT}/${tag}-ownership-unseen.png`, fullPage: true });
    await owner.unroute('**/ownership-transfer');
    await retry.click();
    await owner.getByRole('button', { name: 'Cancelar la transferencia', exact: true }).click();
    await says(owner, tag, 'Cancelaste la transferencia.');

    // Offered again, the other person rejects it in «Mis proyectos».
    const ana = await signedIn(to);
    await open(ana, '/');
    const top = await ana.evaluate(() => document.querySelector('.status.ownership').getBoundingClientRect().height);
    check(top === 0, `${tag}: without a transfer it takes no room in «Mis proyectos» (${top})`);
    await offer(owner, to);
    await open(ana, '/');
    await says(ana, tag, `${from} te ofrece la propiedad de Taller Norte.`);
    if (tag === 'phone') await checkTargets(ana, tag, '.notice-acts button', 'the answers are');
    await noPageScroll(ana, tag, 'with a transfer to answer');
    await ana.screenshot({ path: `${OUT}/${tag}-ownership-received.png`, fullPage: true });
    await ana.getByRole('button', { name: 'Rechazar', exact: true }).click();
    await says(ana, tag, 'Rechazaste la propiedad.');

    // The third time they accept it.
    await open(owner, '/organization');
    check(await pending(owner).count() === 0, `${tag}: the owner no longer sees the rejected one`);
    await offer(owner, to);
    await open(ana, '/');
    await ana.getByRole('button', { name: 'Aceptar', exact: true }).click();
    await checkDialog(ana, tag, 'Aceptar la propiedad de Taller Norte', `${from} quedará como admin`, 'Aceptar la propiedad');
    await ana.screenshot({ path: `${OUT}/${tag}-ownership-accept.png` });
    await confirm(ana);
    await says(ana, tag, 'Ahora eres owner de Taller Norte.');
    await ana.screenshot({ path: `${OUT}/${tag}-ownership-accepted.png`, fullPage: true });

    // The page of the previous owner is still open.
    await owner.getByRole('button', { name: 'Cancelar la transferencia', exact: true }).click();
    await says(owner, tag, 'Tu papel ya no te deja hacer esto.');
    // The notice comes first and the list is asked for again afterwards.
    await row(owner, to).filter({ hasText: 'Owner' }).waitFor({ timeout: 10000 }).catch(() => {});
    check((await row(owner, to).innerText()).includes('Owner'), `${tag}: ${to} is listed as owner`);
    check((await row(owner, from).innerText()).includes('Admin'), `${tag}: ${from} is listed as admin`);
    check(await more(owner, to).count() === 0, `${tag}: and the new owner's row has no menu`);
    await owner.screenshot({ path: `${OUT}/${tag}-ownership-previous.png`, fullPage: true });

    // The new one sees what the owner sees.
    await open(ana, '/organization');
    await ana.waitForSelector('.codebox .code-value');
    await more(ana, from).click();
    const items = (await ana.locator('.menu.row [role=menuitem]').allInnerTexts()).map((text) => text.trim());
    check(items.includes('Transferir la propiedad') && items.includes('Quitar como admin'), `${tag}: ${to} acts as the owner (${items})`);
    await ana.keyboard.press('Escape');

    check(errors.length === 0, `${tag}: no errors on the page (${errors.join('; ')})`);
    for (const context of contexts) await context.close();
    from = to;
  }

  await browser.close();
  console.log(failures.length ? `${failures.length} failed` : 'all passed');
  process.exit(failures.length ? 1 : 0);
})().catch((error) => { console.error(error); process.exit(1); });
