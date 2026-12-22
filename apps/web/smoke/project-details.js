// Browser smoke test of changing and deleting a project (E2-3, E2-4, D68),
// on the mounted page against the real server.
//
// It checks what the scenarios of `ceiba-ui` cannot: the dialogs with the
// keyboard and the focus, the issue keys on the board after changing the key
// of the project, a link with the old key, and that on a phone (390 × 844)
// the page never scrolls sideways and the dialogs fit.
//
// Needs a server on a new, empty database, serving the built interface, at
// http://127.0.0.1:8080 or at CEIBA_SMOKE_URL:
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
//   node apps/web/smoke/project-details.js <folder for the screenshots>
//
// It founds the organization itself, so it runs once per database.
const { chromium } = require('playwright');

const BASE = process.env.CEIBA_SMOKE_URL || 'http://127.0.0.1:8080';
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };

(async () => {
  const browser = await chromium.launch();
  // A server on localhost behind HTTPS has a certificate of its own.
  const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, locale: 'es-ES', ignoreHTTPSErrors: true });
  const call = async (method, path, data) => {
    const response = await context.request.fetch(`${BASE}/api/v1${path}`, { method, data });
    const json = response.headers()['content-type']?.includes('json');
    return { status: response.status(), body: json ? await response.json() : null };
  };
  let a = await call('POST', '/organizations', {
    organization_name: 'Taller Norte', username: 'lucia.m', email: 'lucia@example.com', password: 'Clave-segura-1',
  });
  check(a.status === 201, `found the organization (${a.status})`);
  const org = a.body.organization_id;
  a = await call('POST', '/sessions', { username: 'lucia.m', password: 'Clave-segura-1' });
  check(a.status === 201, `sign in (${a.status})`);
  const projects = {};
  for (const [name, key] of [['Portal de clientes', 'PC'], ['Sitio web', 'WEB']]) {
    a = await call('POST', `/organizations/${org}/projects`, { name, key, template: 'scrum', language: 'es' });
    projects[key] = a.body.project_id;
  }
  const project = projects.PC;
  // The workflow is prepared in reaction to the creation of the project.
  for (let i = 0; i < 50; i += 1) {
    a = await call('GET', `/organizations/${org}/projects/${project}/workflow`);
    if (a.status === 200) break;
    await new Promise((done) => setTimeout(done, 200));
  }
  a = await call('POST', `/organizations/${org}/projects/${project}/issues`, { type: 'task', title: 'Publicar la aplicación' });
  check(a.status === 201, `create an issue (${a.status})`);

  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', (error) => errors.push(error.message));
  await page.goto(`${BASE}/projects/${project}`);
  await page.waitForSelector('.card .key');

  // Change the name, the key and the description.
  await page.getByRole('button', { name: 'Editar proyecto' }).click();
  await page.waitForSelector('dialog[open] #project-name');
  check(await page.locator('#project-name').inputValue() === 'Portal de clientes', 'the form has the name of now');
  await page.locator('#project-key').fill('WEB');
  await page.keyboard.press('Enter');
  await page.waitForSelector('#project-key[aria-invalid="true"]');
  check(true, 'the key of another project is refused on its field');
  await page.locator('#project-name').click();
  await page.keyboard.press('Control+A');
  await page.keyboard.type('Tienda');
  await page.locator('#project-key').click();
  await page.keyboard.press('Control+A');
  await page.keyboard.type('shop');
  await page.locator('#project-description').click();
  await page.keyboard.type('Venta en línea.\nDos líneas.');
  check(await page.locator('#project-name').inputValue() === 'Tienda', 'typing key by key keeps the text');
  await page.screenshot({ path: `${OUT}/project-edit.png` });
  await page.getByRole('button', { name: 'Guardar' }).click();
  await page.waitForSelector('dialog[open]', { state: 'detached' });
  check(await page.locator('.proj-head h1').innerText() === 'Tienda', 'the head shows the new name');
  await page.getByText('SHOP-1').first().waitFor();
  check(true, 'the issues take the new key');
  await page.screenshot({ path: `${OUT}/project-head.png` });

  // A link with the old key opens it and corrects the address.
  await page.goto(`${BASE}/projects/PC`);
  await page.waitForSelector('.card .key');
  check(new URL(page.url()).pathname === `/projects/${project}`, `the old key opens it (${page.url()})`);

  // On a phone.
  await page.setViewportSize({ width: 390, height: 844 });
  const fits = () => page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth);
  check(await fits(), 'the page does not scroll sideways on a phone');
  await page.getByRole('button', { name: 'Eliminar proyecto' }).click();
  await page.waitForSelector('dialog[open] #deleted-key');
  check(await fits(), 'the dialog fits on a phone');
  await page.screenshot({ path: `${OUT}/project-delete-phone.png` });
  await page.setViewportSize({ width: 1280, height: 800 });

  // Escape closes it and gives the focus back.
  await page.keyboard.press('Escape');
  await page.waitForSelector('dialog[open]', { state: 'detached' });
  check(await page.evaluate(() => document.activeElement?.textContent) === 'Eliminar proyecto', 'Escape gives the focus back');

  // Delete it.
  await page.getByRole('button', { name: 'Eliminar proyecto' }).click();
  await page.locator('#deleted-key').fill('PC');
  await page.keyboard.press('Enter');
  await page.getByText('Esa no es la clave del proyecto.').waitFor();
  await page.locator('#deleted-key').fill('shop');
  await page.keyboard.press('Enter');
  await page.waitForURL(`${BASE}/projects`);
  await page.getByRole('cell', { name: 'Sitio web', exact: true }).waitFor();
  check(await page.getByText('Tienda').count() === 0, 'the deleted project is not in the list');
  a = await call('GET', `/organizations/${org}/projects/${project}/issues`);
  check(a.status === 404, `its issues are out of reach (${a.status})`);

  check(errors.length === 0, `no errors on the page ${errors.join(' | ')}`);
  await browser.close();
  console.log(failures.length ? `${failures.length} failed` : 'all passed');
  process.exit(failures.length ? 1 : 0);
})().catch((error) => { console.error(error); process.exit(1); });
