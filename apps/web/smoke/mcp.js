// Browser smoke test of connecting an AI assistant (E1-12, E14-7, D73), on
// the mounted page against the real server, at the width of a computer
// (1280 × 800) and of a phone (390 × 844).
//
// It checks what the scenarios cannot: the section comes with its plugin,
// the command it shows carries an address and a token that really let an
// assistant in, what the assistant writes reaches the board, revoking the
// token from the page shuts it out, and nothing scrolls sideways.
//
// Needs a server on a new, empty database, serving the built interface:
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
//   node apps/web/smoke/mcp.js <folder for the screenshots>
//
// It founds the organization itself, so it runs once per database.
//
// Covers: E1-12, E14-7
const { chromium } = require('playwright');

const BASE = process.env.CEIBA_SMOKE_BASE || 'http://127.0.0.1:8080';
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };
const COMPUTER = { viewport: { width: 1280, height: 800 }, locale: 'es-ES', deviceScaleFactor: 2 };
const PHONE = { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, locale: 'en-US', deviceScaleFactor: 2 };
const PASSWORD = 'Clave-segura-1';

(async () => {
  const browser = await chromium.launch();
  const errors = [];
  const api = `${BASE}/api/v1`;
  const open = async (options) => {
    const context = await browser.newContext(options);
    const r = await context.request.post(`${api}/sessions`, { data: { username: 'lucia.m', password: PASSWORD } });
    check(r.status() === 201, `lucia.m signs in (${r.status()})`);
    const page = await context.newPage();
    page.on('pageerror', (e) => errors.push(e.message));
    page.on('console', (m) => { if (/Content Security Policy/.test(m.text())) errors.push(m.text()); });
    return { page, context, request: context.request };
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
  const { page, context, request } = await open(COMPUTER);
  await context.grantPermissions(['clipboard-read', 'clipboard-write'], { origin: BASE });
  const { project_id: project } = await (await request.post(`${org}/projects`, { data: {
    name: 'Portal de clientes', key: 'PC', template: 'scrum', language: 'es',
  } })).json();

  // Without the plugin there is nothing about assistants.
  const section = page.locator('section', { has: page.locator('#assistant-title') });
  await page.goto(`${BASE}/account`);
  await page.locator('#password-title').waitFor();
  await page.waitForTimeout(500);
  check(await section.count() === 0, 'no section without the plugin');

  await request.put(`${org}/plugins`, { data: { use: 'personal', chosen: [], revision: 0 } });
  await page.goto(`${BASE}/plugins`);
  await page.locator('.plugin', { hasText: 'Conectar por MCP' }).click();
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${OUT}/mcp-plugins.png`, fullPage: true });
  const saved = page.waitForResponse((r) => r.request().method() === 'PUT' && r.url().endsWith('/plugins'));
  await page.getByRole('button', { name: 'Guardar', exact: true }).click();
  check((await saved).status() === 200, 'the plugin is chosen on its page');

  // The token, from the page, where the plugins lead.
  await page.getByRole('link', { name: 'Conectar mi asistente' }).waitFor();
  await noSideways(page, 'the plugins');
  await page.screenshot({ path: `${OUT}/mcp-plugins-enlace.png`, fullPage: true });
  await page.getByRole('link', { name: 'Conectar mi asistente' }).click();
  await page.waitForURL('**/account');
  await page.waitForFunction(() => document.activeElement?.id === 'assistant-title');
  check(await section.locator('#assistant-title').innerText() === 'Conectar por MCP', 'the link leads to its section');
  check(await page.locator('#assistant-title').evaluate((title) => {
    const { top, bottom } = title.getBoundingClientRect();
    return top >= 0 && bottom <= window.innerHeight;
  }), 'which is in sight');
  await page.screenshot({ path: `${OUT}/mcp-seccion.png` });
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${OUT}/mcp-vacia.png`, fullPage: true });
  check(await section.locator('input[type=radio]').first().isChecked(), 'only seeing is the answer at first');
  await section.getByRole('button', { name: 'Crear token' }).click();
  check(await section.locator('.err').count() === 1, 'it asks for the name');
  await page.locator('#token-name').fill('Claude Code en la portátil');
  await section.locator('.choice', { hasText: 'Ver y cambiar' }).click();
  await section.getByRole('button', { name: 'Crear token' }).click();
  await section.locator('.command').waitFor();
  const command = await section.locator('.command').innerText();
  const parts = /^claude mcp add --transport http ceiba (\S+) --header "Authorization: Bearer (ceiba_[0-9a-f]{64})"$/.exec(command);
  check(parts !== null, 'the command is whole');
  const [, address, token] = parts;
  check(address === `${BASE}/api/v1/mcp`, `with the address of this server (${address})`);
  await section.getByRole('button', { name: 'Copiar comando' }).click();
  await section.locator('.copied', { hasText: /./ }).waitFor();
  check(await page.evaluate(() => navigator.clipboard.readText()) === command, 'and it is copied');
  await section.locator('tbody tr').first().waitFor();
  await noSideways(page, 'the account');
  await page.screenshot({ path: `${OUT}/mcp-token.png`, fullPage: true });

  // An assistant with it: no cookies, only the token.
  const ask = async (method, params = {}) => fetch(address, {
    method: 'POST',
    headers: { authorization: `Bearer ${token}`, 'content-type': 'application/json', accept: 'application/json, text/event-stream' },
    body: JSON.stringify({ jsonrpc: '2.0', id: 1, method, params }),
  });
  const hello = await (await ask('initialize', { protocolVersion: '2025-11-25', capabilities: {}, clientInfo: { name: 'smoke', version: '1' } })).json();
  check(hello.result?.protocolVersion === '2025-11-25', 'the assistant is greeted');
  const { result: { tools } } = await (await ask('tools/list')).json();
  check(tools.length === 8, `it has its eight tools (${tools.length})`);
  const made = await (await ask('tools/call', { name: 'create_issue', arguments: { project: 'PC', title: 'Tarea del asistente' } })).json();
  check(made.result && !made.result.isError, `it creates an issue (${JSON.stringify(made).slice(0, 200)})`);
  await page.goto(`${BASE}/projects/${project}`);
  await page.getByText('Tarea del asistente').first().waitFor({ timeout: 10000 });
  check(true, 'which is on the board');

  // The text is gone for good; revoking shuts the assistant out.
  await page.goto(`${BASE}/account`);
  await section.locator('tbody tr').first().waitFor();
  check(await section.locator('.command').count() === 0, 'the token is not shown again');
  check(!(await page.content()).includes(token), 'nor is it anywhere in the page');

  const phone = await open(PHONE);
  await phone.page.goto(`${BASE}/account`);
  await phone.page.locator('#token-name').fill('Phone');
  await phone.page.getByRole('button', { name: 'Create token' }).tap();
  await phone.page.locator('.command').waitFor();
  await phone.page.waitForTimeout(400);
  await noSideways(phone.page, 'the account on a phone');
  await phone.page.screenshot({ path: `${OUT}/mcp-telefono.png`, fullPage: true });

  await page.waitForTimeout(100);
  await section.getByRole('button', { name: 'Revocar' }).first().click();
  await section.getByText('Token revocado.').waitFor();
  await page.screenshot({ path: `${OUT}/mcp-revocado.png`, fullPage: true });
  check((await ask('tools/list')).status === 401, 'the assistant is shut out');

  check(errors.length === 0, `no page errors (${errors.join('; ')})`);
  await browser.close();
  console.log(failures.length ? `\n${failures.length} FAILED` : '\nall ok');
  process.exit(failures.length ? 1 : 0);
})().catch((e) => { console.error(e); process.exit(1); });
