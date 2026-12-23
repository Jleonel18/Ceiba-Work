// Browser smoke test of the plugins an installation carries and of erasing
// what one left behind (E11-1, E11-2, D79), on the mounted page against the
// real server, at the width of a computer (1280 × 800) and of a phone
// (390 × 844).
//
// It checks what the scenarios of `ceiba-ui` cannot: that turning a plugin
// off keeps its data and offers to erase it; that erasing asks first, does
// it on the server and leaves the other plugins as they were; and that a
// server told to carry only some plugins offers no others, in the page or in
// the questions.
//
// Needs a server on a new, empty database, serving the built interface and
// started without the plugin of AI:
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_PLUGINS=notifications,email,github,mcp \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
//   node apps/web/smoke/plugins.js <folder for the screenshots>
//
// It founds the organization itself, so it runs once per database.
//
// The stories it walks, read by `apps/web/tests/mvp_traceability.rs` (D58):
// Covers: E11-1, E11-2
const { chromium } = require('playwright');

const BASE = process.env.CEIBA_SMOKE_BASE || 'http://127.0.0.1:8080';
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

const offered = (page) => page.locator('.plugin input').evaluateAll((all) => all.map((box) => box.name));
const ticked = (page) => page.locator('.plugin input:checked').evaluateAll((all) => all.map((box) => box.name));
const kept = (page) => page.locator('.kept li b').allTextContents();
const noSideways = async (page, what) => {
  const wide = await page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth);
  check(!wide, `${what}: nothing overflows sideways`);
};

(async () => {
  const browser = await chromium.launch();
  const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, locale: 'es-ES' });
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', (error) => errors.push(String(error)));
  const call = async (method, path, data) => {
    const response = await context.request.fetch(`${BASE}/api/v1${path}`, { method, data });
    const body = response.headers()['content-type']?.includes('json') ? await response.json() : null;
    return { status: response.status(), body };
  };

  // The questions of the first launch.
  await page.goto(BASE);
  await page.getByRole('button', { name: /En equipo/ }).click();
  await page.locator('.plugin input').first().waitFor();
  check(same(await offered(page), ['notifications', 'email', 'github', 'mcp']), 'the questions offer only the plugins installed');

  let answer = await call('POST', '/organizations', { organization_name: 'Taller Norte', username: 'lucia.m', email: 'lucia@example.com', password: 'Clave-segura-1' });
  check(answer.status === 201, 'founds the organization');
  answer = await call('POST', '/sessions', { login: 'lucia.m', password: 'Clave-segura-1' });
  check(answer.status < 300, 'signs in');
  const org = `/organizations/${(await call('GET', '/me')).body.organization.id}`;
  answer = await call('PUT', `${org}/plugins`, { use: 'team', chosen: ['ai'], revision: 0 });
  check(answer.status === 422 && answer.body.error === 'plugin_not_installed', 'one that is not installed cannot be chosen');
  answer = await call('PUT', `${org}/plugins`, { use: 'team', chosen: ['notifications', 'mcp'], revision: 0 });
  check(answer.status === 200, 'chooses notifications and MCP');
  answer = await call('POST', `${org}/access-tokens`, { name: 'Claude Code', access: 'write' });
  check(answer.status < 300, `connects an assistant (${answer.status})`);

  await page.goto(`${BASE}/plugins`);
  await page.locator('.plugin input').first().waitFor();
  check(same(await offered(page), ['notifications', 'email', 'github', 'mcp']), 'the page offers only the plugins installed');
  check(await page.locator('.kept').count() === 0, 'nothing to erase while the plugin is on');

  // Off: its data stays, and can be erased.
  await page.locator('.plugin input[name=mcp]').uncheck();
  await page.getByRole('button', { name: 'Guardar', exact: true }).click();
  await page.locator('.kept li').waitFor();
  check(same(await kept(page), ['Conectar con IA']), 'the one taken out keeps its data');
  await page.screenshot({ path: `${OUT}/plugins-kept.png`, fullPage: true });

  await page.locator('.plugin input[name=github]').check();
  await page.getByRole('button', { name: 'Conectar con IA' }).click();
  await page.getByRole('button', { name: 'Borrar para siempre' }).waitFor();
  await page.screenshot({ path: `${OUT}/plugins-erase.png`, fullPage: true });
  await noSideways(page, 'computer');
  await page.setViewportSize({ width: 390, height: 844 });
  await noSideways(page, 'phone');
  await page.screenshot({ path: `${OUT}/plugins-erase-phone.png`, fullPage: true });
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.getByRole('button', { name: 'Conservarlos' }).click();
  check(same(await kept(page), ['Conectar con IA']), 'keeping it changes nothing');

  await page.getByRole('button', { name: 'Conectar con IA' }).click();
  await page.getByRole('button', { name: 'Borrar para siempre' }).click();
  await page.getByText('Datos borrados.').waitFor();
  check(await page.locator('.kept').count() === 0, 'once erased there is nothing left to erase');
  check(same(await ticked(page), ['notifications', 'github']), 'what was being ticked is still so');
  answer = await call('GET', `${org}/plugins`);
  check(same(answer.body.kept, []), 'the server has nothing of it either');

  answer = await call('PUT', `${org}/plugins`, { use: 'team', chosen: ['mcp'], revision: answer.body.revision });
  check(answer.status === 200, 'chooses MCP again');
  answer = await call('GET', `${org}/access-tokens`);
  check(answer.status === 200 && !JSON.stringify(answer.body).includes('Claude Code'), 'the assistant connected before is gone');
  answer = await call('DELETE', `${org}/plugins/mcp/data`);
  check(answer.status === 409 && answer.body.error === 'plugin_in_use', 'the data of one in use is not erased');

  check(errors.length === 0, `no errors in the page ${errors.join(' ')}`);
  await browser.close();
  console.log(failures.length ? `\n${failures.length} failed` : '\nall ok');
  process.exit(failures.length ? 1 : 0);
})().catch((error) => { console.error(error); process.exit(1); });
