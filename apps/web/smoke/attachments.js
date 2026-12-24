// Browser smoke test of the files of an issue (E4-6, D82), on the mounted
// page against the real server, at the width of a computer (1280 × 800)
// and of a phone (390 × 844).
//
// It checks what the scenarios of `ceiba-ui` cannot: that the picker sends
// the file as it is, whatever its name; that the preview of an image is
// drawn under the page's Content-Security-Policy; that «Descargar» keeps
// the same bytes with the same name and leaves the page where it was; that
// a file that is not an image is never shown nor run, not even at its own
// address; that closing the picker does not close the panel; that a file
// that does not fit is not sent; and that removing asks first.
//
// Needs a server on a new, empty database, serving the built interface:
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 cargo run -p ceiba-server
//   node apps/web/smoke/attachments.js <folder for the screenshots>
//
// It founds the organization itself, so it runs once per database.
//
// The stories it walks, read by `apps/web/tests/mvp_traceability.rs` (D58):
// Covers: E4-6
const fs = require('fs');
const { chromium } = require('playwright');
const { until } = require('./until');

const BASE = process.env.CEIBA_SMOKE_BASE || 'http://127.0.0.1:8080';
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };

const PAGE = Buffer.from('<!doctype html><title>malo</title><script>document.title = "corrió"</script>');
const NAME = 'año 1 & más #2+.html';

(async () => {
  // In a system whose language is not UTF-8, Chromium keeps no accent in the
  // name of a download.
  const browser = await chromium.launch({ env: { ...process.env, LC_ALL: 'C.UTF-8' } });
  const context = await browser.newContext({ viewport: { width: 1280, height: 800 }, locale: 'es-ES' });
  const call = async (method, path, data) => {
    const response = await context.request.fetch(`${BASE}/api/v1${path}`, { method, data });
    const body = response.headers()['content-type']?.includes('json') ? await response.json() : null;
    return { status: response.status(), body };
  };
  let a = await call('POST', '/organizations', { organization_name: 'Taller Norte', username: 'lucia.m', email: 'lucia@example.com', password: 'Clave-segura-1' });
  check(a.status === 201, `found the organization (${a.status})`);
  const org = a.body.organization_id;
  a = await call('POST', '/sessions', { username: 'lucia.m', password: 'Clave-segura-1' });
  check(a.status === 200 || a.status === 201, `sign in (${a.status})`);
  a = await call('POST', `/organizations/${org}/projects`, { name: 'Portal de clientes', key: 'PC', template: 'scrum', language: 'es' });
  const project = a.body.project_id;
  const base = `/organizations/${org}/projects/${project}`;
  for (let i = 0; i < 50; i += 1) {
    if ((await call('GET', `${base}/workflow`)).status === 200) break;
    await new Promise((done) => setTimeout(done, 200));
  }
  a = await call('POST', `${base}/issues`, { type: 'task', title: 'Publicar la aplicación' });
  const files = `${base}/issues/${a.body.issue_id}/attachments`;

  const errors = [];
  const watch = (target) => {
    target.on('pageerror', (e) => errors.push(e.message));
    target.on('console', (m) => { if (/Content Security Policy/.test(m.text()) || (m.type() === 'warning' && /reactive/i.test(m.text()))) errors.push(m.text()); });
  };
  const page = await context.newPage();
  watch(page);
  const open = async (target) => {
    await target.goto(`${BASE}/projects/${project}`);
    await target.locator('.card').first().click({ timeout: 15000 });
    await target.waitForSelector('dialog.issue-panel .attachments');
  };
  await open(page);
  const section = page.locator('.attachments');
  const input = page.locator('#attach-file');
  const count = (n) => until(page, (wanted) => document.querySelectorAll('.attachments li').length === wanted, n, { what: `${n} files` });
  await until(page, () => document.querySelector('.attachments')?.textContent.includes('Todavía no hay archivos'));

  // An image, drawn. Its picture is the page itself.
  const image = await page.screenshot({ path: `${OUT}/attachments-empty.png` });
  await input.setInputFiles({ name: 'captura.png', mimeType: 'image/png', buffer: image });
  await count(1);
  await until(page, () => { const img = document.querySelector('.attachments img'); return img?.complete && img.naturalWidth === 1280; }, undefined, { what: 'the preview' });
  check(true, 'the preview of the image is drawn');
  check((await section.locator('li').innerText()).includes('lucia.m'), 'it says who attached it');

  // Anything else: kept with its name, never shown.
  await input.setInputFiles({ name: NAME, mimeType: 'text/html', buffer: PAGE });
  await count(2);
  const second = section.locator('li').nth(1);
  check((await second.locator('.file-name').innerText()) === NAME, 'the name arrives whole');
  check((await second.locator('img').count()) === 0, 'without a preview');
  await page.screenshot({ path: `${OUT}/attachments-panel.png` });
  const [download] = await Promise.all([page.waitForEvent('download'), second.getByRole('link', { name: 'Descargar' }).click()]);
  check(PAGE.equals(fs.readFileSync(await download.path())), 'the download has the same bytes');
  check(download.suggestedFilename() === NAME, `and the same name (${download.suggestedFilename()})`);
  check(await page.locator('dialog.issue-panel').isVisible(), 'the panel stays open');
  const listed = (await call('GET', files)).body.attachments;
  const other = await context.newPage();
  const [direct] = await Promise.all([
    other.waitForEvent('download'),
    other.goto(`${BASE}/api/v1${files}/${listed[1].attachment_id}`).catch(() => {}),
  ]);
  check(direct.suggestedFilename() === NAME && (await other.title()) !== 'corrió', 'at its own address it is downloaded too, not run');
  await other.close();

  // The picker closed without choosing.
  await input.evaluate((element) => element.dispatchEvent(new Event('cancel', { bubbles: true, cancelable: true })));
  await page.waitForTimeout(300);
  check(await page.locator('dialog.issue-panel').isVisible(), 'closing the picker leaves the panel open');

  // One that does not fit.
  let sent = 0;
  page.on('request', (request) => { if (request.method() === 'POST' && request.url().includes('/attachments')) sent += 1; });
  fs.writeFileSync(`${OUT}/large.bin`, Buffer.alloc(10 * 1024 * 1024 + 1, 1));
  await input.setInputFiles(`${OUT}/large.bin`);
  await until(page, () => document.querySelector('.attachments [role=status]')?.textContent.includes('pesa demasiado'));
  check(sent === 0, 'one that does not fit is not sent');
  // One byte less does, and the notice goes.
  fs.writeFileSync(`${OUT}/large.bin`, Buffer.alloc(10 * 1024 * 1024, 1));
  await input.setInputFiles(`${OUT}/large.bin`);
  await count(3);
  check(sent === 1 && !(await section.locator('[role=status]').innerText()), '10 MB fit');
  check((await section.locator('li').nth(2).innerText()).includes('10 MB'), 'and its size is said');
  fs.unlinkSync(`${OUT}/large.bin`);

  // Removing asks first.
  await section.locator('li').nth(1).getByRole('button', { name: 'Quitar' }).click();
  await section.getByRole('button', { name: 'Conservarlo' }).click();
  check((await section.locator('li').count()) === 3, 'it can be kept');
  await section.locator('li').nth(1).getByRole('button', { name: 'Quitar' }).click();
  await page.screenshot({ path: `${OUT}/attachments-remove.png` });
  await section.getByRole('button', { name: 'Quitar el archivo' }).click();
  await count(2);
  check((await call('GET', files)).body.attachments.length === 2, 'the server removed it');
  await page.getByRole('tab', { name: 'Historial' }).click();
  await until(page, (name) => document.querySelector('.history-list')?.textContent.includes(`quitó el archivo ${name}`), NAME, { what: 'the history' });
  check(true, 'the history says it');

  // On a phone.
  const phone = await browser.newContext({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, locale: 'es-ES' });
  await phone.request.post(`${BASE}/api/v1/sessions`, { data: { username: 'lucia.m', password: 'Clave-segura-1' } });
  const small = await phone.newPage();
  watch(small);
  await open(small);
  await until(small, () => document.querySelectorAll('.attachments li').length === 2);
  await small.locator('.attachments').scrollIntoViewIfNeeded();
  await until(small, () => document.querySelector('.attachments img')?.naturalWidth > 0);
  const wide = await small.evaluate(() => {
    const dialog = document.querySelector('dialog.issue-panel');
    return [document.documentElement.scrollWidth, dialog.scrollWidth - dialog.clientWidth];
  });
  check(wide[0] <= 390 && wide[1] <= 0, `phone: nothing scrolls sideways (${wide})`);
  await small.screenshot({ path: `${OUT}/attachments-phone.png` });

  check(errors.length === 0, `no page errors (${errors.join(' | ')})`);
  await browser.close();
  if (failures.length) {
    console.log(`\n${failures.length} failed`);
    process.exit(1);
  }
  console.log('\nall passed');
})();
