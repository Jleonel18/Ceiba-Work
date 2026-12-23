// Browser smoke test of the plugins an installation carries, of erasing what
// one left behind (E11-1, E11-2, D79) and of those of each project (E11-3,
// D80), on the mounted page against the
// real server, at the width of a computer (1280 × 800) and of a phone
// (390 × 844).
//
// It checks what the scenarios of `ceiba-ui` cannot: that turning a plugin
// off keeps its data and offers to erase it; that erasing asks first, does
// it on the server and leaves the other plugins as they were; and that a
// server told to carry only some plugins offers no others, in the page or in
// the questions. And that the admin of a project turns one off there: its tab
// goes, connected assistants no longer see the project, the other projects
// stay as they were, and it all comes back.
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
// Covers: E11-1, E11-2, E11-3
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
  const org = `/organizations/${answer.body.organization_id}`;
  answer = await call('POST', '/sessions', { username: 'lucia.m', password: 'Clave-segura-1' });
  check(answer.status < 300, 'signs in');
  answer = await call('PUT', `${org}/plugins`, { use: 'team', chosen: ['ai'], revision: 0 });
  check(answer.status === 422 && answer.body.code === 'plugin_not_installed', 'one that is not installed cannot be chosen');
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
  check(same(await kept(page), ['Conectar por MCP']), 'the one taken out keeps its data');
  await page.screenshot({ path: `${OUT}/plugins-kept.png`, fullPage: true });

  await page.locator('.plugin input[name=github]').check();
  await page.getByRole('button', { name: 'Conectar por MCP' }).click();
  await page.getByRole('button', { name: 'Borrar para siempre' }).waitFor();
  await page.screenshot({ path: `${OUT}/plugins-erase.png`, fullPage: true });
  await noSideways(page, 'computer');
  await page.setViewportSize({ width: 390, height: 844 });
  await noSideways(page, 'phone');
  await page.screenshot({ path: `${OUT}/plugins-erase-phone.png`, fullPage: true });
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.getByRole('button', { name: 'Conservarlos' }).click();
  check(same(await kept(page), ['Conectar por MCP']), 'keeping it changes nothing');

  await page.getByRole('button', { name: 'Conectar por MCP' }).click();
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
  check(answer.status === 409 && answer.body.code === 'plugin_in_use', 'the data of one in use is not erased');

  // Each project has its own (E11-3).
  answer = await call('GET', `${org}/plugins`);
  answer = await call('PUT', `${org}/plugins`, { use: 'team', chosen: ['notifications', 'github', 'mcp'], revision: answer.body.revision });
  check(answer.status === 200, 'chooses three');
  const projects = {};
  for (const [key, name] of [['PC', 'Portal de clientes'], ['API', 'Servicio']]) {
    answer = await call('POST', `${org}/projects`, { name, key, template: 'scrum' });
    check(answer.status === 201, `creates ${key}`);
    projects[key] = answer.body.project_id;
  }
  answer = await call('POST', `${org}/access-tokens`, { name: 'Claude Code', access: 'read' });
  const token = answer.body.token;
  const seenByAssistant = async () => {
    const response = await context.request.fetch(`${BASE}/api/v1/mcp`, {
      method: 'POST',
      headers: { authorization: `Bearer ${token}`, accept: 'application/json, text/event-stream' },
      data: { jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: 'list_projects', arguments: {} } },
    });
    const text = await response.text();
    return ['Portal de clientes', 'Servicio'].filter((name) => text.includes(name));
  };
  check(same(await seenByAssistant(), ['Portal de clientes', 'Servicio']), 'the assistant sees both projects');

  const tabs = page.locator('.ptabs');
  const own = (name) => page.getByRole('switch', { name });
  const turn = async (name, on) => {
    await own(name).click();
    await page.locator(`.switch[aria-label="${name}"][aria-checked="${on}"][aria-disabled="false"]`).waitFor();
  };
  await page.goto(`${BASE}/projects/${projects.PC}`);
  await tabs.getByRole('link', { name: 'GitHub' }).waitFor();
  await tabs.getByRole('link', { name: 'Plugins' }).click();
  await page.waitForURL('**/plugins');
  await own('GitHub').waitFor();
  check(await page.locator('.project-plugins .switch[aria-checked=true]').count() === 3, 'all three are on in the project');
  await page.screenshot({ path: `${OUT}/project-plugins.png`, fullPage: true });
  await turn('GitHub', false);
  await tabs.getByRole('link', { name: 'GitHub' }).waitFor({ state: 'detached' });
  check(await page.getByRole('link', { name: /Configurar/ }).count() === 0, 'nor is there anything to set up');
  check(await own('GitHub').evaluate((one) => one === document.activeElement), 'the switch keeps the focus');
  const connect = page.getByRole('link', { name: 'Conectar mi asistente' });
  check(await connect.count() === 1, 'the assistant is connected from there');
  await page.setViewportSize({ width: 390, height: 844 });
  await noSideways(page, 'connecting from the project, phone');
  await page.screenshot({ path: `${OUT}/project-plugins-on-phone.png`, fullPage: true });
  await page.setViewportSize({ width: 1280, height: 800 });
  await turn('Conectar por MCP', false);
  check(await connect.count() === 0, 'and not while it is off');
  check(same(await seenByAssistant(), ['Servicio']), 'the assistant no longer sees the project, and does the other');
  await noSideways(page, 'project, computer');
  await page.setViewportSize({ width: 390, height: 844 });
  await noSideways(page, 'project, phone');
  await page.screenshot({ path: `${OUT}/project-plugins-phone.png`, fullPage: true });
  await page.setViewportSize({ width: 1280, height: 800 });

  await page.reload();
  await own('GitHub').waitFor();
  check(await own('GitHub').getAttribute('aria-checked') === 'false', 'it stays off after opening it again');
  await page.goto(`${BASE}/projects/${projects.PC}/github`);
  await page.waitForURL(`**/projects/${projects.PC}`);
  check(true, 'its address leads to the board');
  await page.goto(`${BASE}/projects/${projects.API}`);
  await tabs.getByRole('link', { name: 'GitHub' }).waitFor();
  check(true, 'the other project keeps it');

  await page.goto(`${BASE}/projects/${projects.PC}/plugins`);
  await own('GitHub').waitFor();
  await context.setOffline(true);
  await own('GitHub').click();
  await page.locator('.project-plugins .status:not(:empty)').waitFor();
  check(await own('GitHub').getAttribute('aria-checked') === 'false', 'without network the switch goes back, and says why');
  await page.screenshot({ path: `${OUT}/project-plugins-failed.png`, fullPage: true });
  await context.setOffline(false);
  await turn('GitHub', true);
  check(await page.locator('.project-plugins .status:not(:empty)').count() === 0, 'and once it works, no longer');
  await page.getByRole('link', { name: 'Configurar: GitHub' }).click();
  await page.waitForURL('**/github');
  await page.getByRole('heading', { name: 'GitHub' }).waitFor();

  check(errors.length === 0, `no errors in the page ${errors.join(' ')}`);
  await browser.close();
  console.log(failures.length ? `\n${failures.length} failed` : '\nall ok');
  process.exit(failures.length ? 1 : 0);
})().catch((error) => { console.error(error); process.exit(1); });
