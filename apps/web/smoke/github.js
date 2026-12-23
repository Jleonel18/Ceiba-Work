// Browser smoke test of the GitHub plugin (E12-1, E12-2, E12-3, D74), on the
// mounted page against the real server, at the width of a computer
// (1280 × 800) and of a phone (390 × 844).
//
// It checks what the scenarios cannot: that the tab comes with its plugin,
// that a repository connected from the page reaches the panel of the issue
// its pull request names, with links that open apart, that the token is
// nowhere in what the browser gets, that with GitHub off in the project what
// was left connected can still be disconnected, and that nothing scrolls
// sideways.
// GitHub is played by this script: nothing leaves the computer.
//
// Needs a server on a new, empty database, serving the built interface, that
// asks this script instead of GitHub:
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 \
//   CEIBA_GITHUB_API_URL=http://127.0.0.1:8099 \
//   CEIBA_SECRET_KEY=$(openssl rand -base64 32) cargo run -p ceiba-server
//   node apps/web/smoke/github.js <folder for the screenshots>
//
// It founds the organization itself, so it runs once per database.
//
// Covers: E11-3, E12-1, E12-2, E12-3
const http = require('node:http');
const { chromium } = require('playwright');

const BASE = process.env.CEIBA_SMOKE_BASE || 'http://127.0.0.1:8080';
const GITHUB_PORT = Number(process.env.CEIBA_SMOKE_GITHUB_PORT || 8099);
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };
const COMPUTER = { viewport: { width: 1280, height: 800 }, locale: 'es-ES', deviceScaleFactor: 2 };
const PHONE = { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, locale: 'en-US', deviceScaleFactor: 2 };
const PASSWORD = 'Clave-segura-1';
const TOKEN = 'github_pat_prueba_0123456789';
const WEB = 'https://github.com/acme/tienda';

// GitHub, as far as the server asks it.
const github = { token: TOKEN, merged: false };
const commit = (oid, message) => ({
  oid, message, url: `${WEB}/commit/${oid}`, committedDate: new Date().toISOString(), author: { name: 'Luis', user: { login: 'luis' } },
});
const page1 = (nodes) => ({ nodes, pageInfo: { hasNextPage: false, endCursor: null } });
const answer = (query) => {
  if (query.includes('nameWithOwner')) return { nameWithOwner: 'acme/tienda' };
  if (query.includes('defaultBranchRef')) return { defaultBranchRef: { target: { history: page1([commit('a1b2c3d4', 'PC-1 Prepara el pago\n\nMás detalle')]) } } };
  if (query.includes('refs(')) {
    return { refs: page1([{ name: 'pc-1-pagar-con-tarjeta', repository: { url: WEB }, target: { history: { nodes: [] } } }]) };
  }
  const open = query.includes('[OPEN]');
  return { pullRequests: page1(open === github.merged ? [] : [{
    number: 7, title: 'PC-1 Pagar con tarjeta', url: `${WEB}/pull/7`, state: open ? 'OPEN' : 'MERGED', isDraft: false,
    headRefName: 'pc-1-pagar-con-tarjeta', updatedAt: new Date().toISOString(), reviewDecision: 'APPROVED', author: { login: 'luis' },
    recent: { nodes: [] }, latest: { nodes: [{ commit: { statusCheckRollup: { state: 'SUCCESS' } } }] },
  }]) };
};
const fake = http.createServer((request, response) => {
  let body = '';
  request.on('data', (chunk) => { body += chunk; });
  request.on('end', () => {
    const known = request.headers.authorization === `Bearer ${github.token}`;
    response.writeHead(known ? 200 : 401, { 'content-type': 'application/json' });
    const asked = JSON.parse(body);
    const exists = asked.variables.name.toLowerCase() === 'tienda';
    response.end(JSON.stringify(!known ? { message: 'Bad credentials' }
      : exists ? { data: { repository: answer(asked.query) } }
        : { data: { repository: null }, errors: [{ type: 'NOT_FOUND', message: 'no' }] }));
  });
});

(async () => {
  await new Promise((resolve) => { fake.listen(GITHUB_PORT, '127.0.0.1', resolve); });
  const browser = await chromium.launch();
  const errors = [];
  const received = [];
  const api = `${BASE}/api/v1`;
  const open = async (options) => {
    const context = await browser.newContext(options);
    const r = await context.request.post(`${api}/sessions`, { data: { username: 'lucia.m', password: PASSWORD } });
    check(r.status() === 201, `lucia.m signs in (${r.status()})`);
    const page = await context.newPage();
    page.on('pageerror', (e) => errors.push(e.message));
    page.on('console', (m) => { if (/Content Security Policy/.test(m.text())) errors.push(m.text()); });
    page.on('response', async (r) => {
      if (/\/github/.test(r.url()) && r.url().startsWith(api)) received.push(await r.text().catch(() => ''));
    });
    return { page, request: context.request };
  };
  const noSideways = async (page, what) => {
    const wide = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
    check(!wide, `${what}: the page does not scroll sideways`);
  };
  const none = await browser.newContext();
  const founded = await (await none.request.post(`${api}/organizations`, { data: {
    organization_name: 'Taller Norte', username: 'lucia.m', email: 'lucia@example.com', password: PASSWORD,
  } })).json();
  const org = `${api}/organizations/${founded.organization_id}`;
  const { page, request } = await open(COMPUTER);
  const { project_id: project } = await (await request.post(`${org}/projects`, { data: {
    name: 'Portal de clientes', key: 'PC', template: 'scrum', language: 'es',
  } })).json();
  const issues = `${org}/projects/${project}/issues`;
  for (let tries = 0; tries < 50; tries += 1) {
    if ((await request.get(`${org}/projects/${project}/workflow`)).ok()) break;
    await page.waitForTimeout(100);
  }
  for (const title of ['Pagar con tarjeta', 'Corregir el pie']) {
    check((await request.post(issues, { data: { type: 'task', title } })).status() === 201, `«${title}» is created`);
  }

  // Without the plugin there is no tab.
  const tab = page.locator('.ptabs a', { hasText: 'GitHub' });
  await page.goto(`${BASE}/projects/${project}`);
  await page.getByText('Pagar con tarjeta').first().waitFor();
  check(await tab.count() === 0, 'no tab without the plugin');
  await request.put(`${org}/plugins`, { data: { use: 'personal', chosen: ['github'], revision: 0 } });
  await page.reload();
  await tab.click();
  await page.waitForURL('**/github');
  await page.locator('#repository-name').waitFor();
  await noSideways(page, 'the empty tab');
  await page.screenshot({ path: `${OUT}/github-vacio.png`, fullPage: true });

  // What cannot be connected says why in its field.
  const connect = page.getByRole('button', { name: 'Conectar', exact: true });
  await connect.click();
  check(await page.locator('.github .err').count() === 2, 'it asks for both things');
  await page.locator('#repository-name').fill(WEB);
  await page.locator('#repository-token').fill('otro-token');
  await connect.click();
  await page.locator('#repository-token-msg .err').waitFor();
  await page.screenshot({ path: `${OUT}/github-token-malo.png`, fullPage: true });
  await page.locator('#repository-token').fill(TOKEN);
  await connect.click();
  await page.locator('.repositories h3', { hasText: 'acme/tienda' }).waitFor();
  await page.locator('.repositories .state', { hasText: 'Al día' }).waitFor({ timeout: 15000 });
  check(await page.locator('#repository-token').inputValue() === '', 'the token is not kept in the form');
  await noSideways(page, 'the tab');
  await page.screenshot({ path: `${OUT}/github-conectado.png`, fullPage: true });

  // The issue shows what names it; the other one, how to name it.
  const openIssue = async (on, title) => {
    await on.goto(`${BASE}/projects/${project}`);
    await on.getByText(title).first().click();
    await on.locator('.issue-github').waitFor();
    return on.locator('.issue-github');
  };
  let section = await openIssue(page, 'Pagar con tarjeta');
  const said = await section.innerText();
  check(/#7 PC-1 Pagar con tarjeta/.test(said) && /Abierto · Comprobaciones en verde · Aprobado · acme\/tienda/.test(said), `the pull request (${said})`);
  check(/pc-1-pagar-con-tarjeta/.test(said) && /PC-1 Prepara el pago/.test(said) && !/Más detalle/.test(said), 'the branch and the commit, by its first line');
  const link = section.locator('a').first();
  check(await link.getAttribute('href') === `${WEB}/pull/7` && await link.getAttribute('target') === '_blank', 'it leads to GitHub, apart');
  await section.scrollIntoViewIfNeeded();
  await page.screenshot({ path: `${OUT}/github-tarea.png` });
  section = await openIssue(page, 'Corregir el pie');
  check(/PC-2/.test(await section.innerText()), 'the other issue says how to name it');

  // Merged in GitHub, and asked again, from a phone.
  github.merged = true;
  const phone = (await open(PHONE)).page;
  await phone.goto(`${BASE}/projects/${project}/github`);
  await phone.getByRole('button', { name: 'Sync now' }).tap();
  await phone.locator('.repositories .state', { hasText: 'Up to date' }).waitFor();
  await noSideways(phone, 'the tab on a phone');
  await phone.screenshot({ path: `${OUT}/github-telefono.png`, fullPage: true });
  section = await openIssue(phone, 'Pagar con tarjeta');
  check(/Merged/.test(await section.innerText()), 'the pull request is merged');
  await noSideways(phone, 'the issue on a phone');
  await section.scrollIntoViewIfNeeded();
  await phone.screenshot({ path: `${OUT}/github-tarea-telefono.png` });

  // A token that no longer works is told in its repository.
  github.token = 'another';
  await page.goto(`${BASE}/projects/${project}/github`);
  await page.getByRole('button', { name: 'Sincronizar ahora' }).click();
  await page.locator('.repositories .state', { hasText: 'ya no acepta su token' }).waitFor();
  await page.screenshot({ path: `${OUT}/github-problema.png`, fullPage: true });
  await page.getByRole('button', { name: 'Desconectar' }).click();
  await page.getByText('¿Desconectarlo?').waitFor();
  await page.screenshot({ path: `${OUT}/github-desconectar.png`, fullPage: true });
  await page.getByRole('button', { name: 'Desconectar' }).click();
  await page.getByText('Repositorio desconectado.').waitFor();
  check(await page.locator('.repositories').count() === 0, 'and disconnected');

  // Off in the project, what is left connected goes from the tab «Plugins».
  github.token = TOKEN;
  await page.locator('#repository-name').fill(WEB);
  await page.locator('#repository-token').fill(TOKEN);
  await connect.click();
  await page.locator('.repositories .state', { hasText: 'Al día' }).waitFor({ timeout: 15000 });
  await page.goto(`${BASE}/projects/${project}/plugins`);
  const toggle = page.getByRole('switch', { name: 'GitHub' });
  await toggle.click();
  const left = page.locator('.project-plugins .repositories h3', { hasText: 'acme/tienda' });
  await left.waitFor();
  check(await tab.count() === 0, 'off, the tab is gone and the repository is told');
  check(await page.getByRole('button', { name: 'Sincronizar ahora' }).count() === 0, 'and it cannot be synced');
  await page.screenshot({ path: `${OUT}/github-apagado.png`, fullPage: true });
  await phone.goto(`${BASE}/projects/${project}/plugins`);
  await phone.getByRole('button', { name: 'Disconnect' }).tap();
  await noSideways(phone, 'what is left, on a phone');
  await phone.screenshot({ path: `${OUT}/github-apagado-telefono.png`, fullPage: true });
  await page.getByRole('button', { name: 'Desconectar' }).click();
  await page.getByText('Se borra su token').waitFor();
  await page.getByRole('button', { name: 'Desconectar' }).click();
  await page.getByText('Repositorio desconectado.').waitFor();
  check(await left.count() === 0, 'disconnected with GitHub off');
  await page.screenshot({ path: `${OUT}/github-apagado-desconectado.png`, fullPage: true });
  await toggle.click();
  await tab.click();
  await page.locator('#repository-name').waitFor();
  check(await page.locator('.repositories').count() === 0, 'and it does not come back');

  check(received.length > 5 && !received.some((text) => text.includes(TOKEN)), 'the token never comes back');
  check(errors.length === 0, `no page errors (${errors.join('; ')})`);
  await browser.close();
  fake.close();
  console.log(failures.length ? `\n${failures.length} FAILED` : '\nall ok');
  process.exit(failures.length ? 1 : 0);
})().catch((e) => { console.error(e); process.exit(1); });
