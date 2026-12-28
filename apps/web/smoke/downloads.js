// Browser walk of the plugins that the desktop downloads (E11-5, D93), on
// the page «Plugins» of the local mode, as `local.js` serves it.
//
// The process of the test carries every plugin inside, so what this walk
// pretends is the program of each one: which work apart, which are missing
// and how each download ends. The choice, the page and everything else are
// real. The programs themselves are tested in `crates/adapters/plugin-programs`,
// `apps/plugins` and `apps/desktop`.
//
//   (cd apps/web && trunk build)
//   cargo build -p ceiba-wiring --example local_desktop
//   node apps/web/smoke/downloads.js <folder for the screenshots>
//
// Covers: E11-5, E11-6, E11-8, E11-9
const { chromium } = require('playwright');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { spawn } = require('node:child_process');

const ROOT = path.resolve(__dirname, '../../..');
const BIN = path.resolve(process.env.CEIBA_LOCAL_BIN || path.join(ROOT, 'target/debug/examples/local_desktop'));
const WEB_DIR = path.resolve(process.env.CEIBA_WEB_DIR || path.join(ROOT, 'apps/web/dist'));
const LISTEN = process.env.CEIBA_LISTEN || '127.0.0.1:8091';
const BASE = `http://${LISTEN}`;
const OUT = path.resolve(process.argv[2] || '.');
const failures = [];
const check = (ok, what) => {
  if (!ok) failures.push(what);
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
};

const TEXTS = {
  es: {
    save: 'Guardar', onSave: 'Se descarga al guardar.', running: 'Descargando…',
    failed: 'No se pudo descargar.', again: 'Reintentar', refused: 'no es de Ceiba',
    missing: 'Falta descargarlo.', download: 'Descargar',
  },
  en: {
    save: 'Save', onSave: 'Downloaded when you save.', running: 'Downloading…',
    failed: 'It could not be downloaded.', again: 'Retry', refused: 'not from Ceiba',
    missing: 'Not downloaded yet.', download: 'Download',
  },
};
const APART = ['github', 'ai'];

async function pass(browser, lang, phone) {
  const t = TEXTS[lang];
  const name = `${lang}-${phone ? 'phone' : 'computer'}`;
  const data = fs.mkdtempSync(path.join(os.tmpdir(), 'ceiba-downloads-'));
  const server = spawn(BIN, [], {
    env: { ...process.env, CEIBA_DATA_DIR: data, CEIBA_WEB_DIR: WEB_DIR, CEIBA_LISTEN: LISTEN },
    stdio: 'ignore',
  });
  try {
    const context = await browser.newContext({
      viewport: phone ? { width: 390, height: 844 } : { width: 1280, height: 800 },
      isMobile: phone, hasTouch: phone, locale: lang === 'es' ? 'es-MX' : 'en-US',
      deviceScaleFactor: 2,
    });
    const page = await context.newPage();
    page.setDefaultTimeout(8000);
    const errors = [];
    page.on('pageerror', (e) => errors.push(e.message));
    page.on('console', (m) => { if (/Content Security Policy/.test(m.text())) errors.push(m.text()); });

    for (let tries = 0; tries < 100; tries += 1) {
      if (await context.request.get(`${BASE}/api/v1/plugins`).then((r) => r.ok(), () => false)) break;
      await new Promise((resolve) => { setTimeout(resolve, 100); });
    }
    const opened = await context.request.post(`${BASE}/api/v1/workspace`, {
      data: { username: 'ana', organization_name: 'Mi taller' }, headers: { origin: BASE },
    });
    check(opened.status() === 201, `${name}: the workspace opens`);

    // The programs that are on the pretended computer.
    const here = new Set();
    const ends = [];
    let asked = 0;
    const json = (route, body, status = 200) => route.fulfill({
      status, contentType: 'application/json', body: JSON.stringify(body),
    });
    await page.route('**/api/v1/plugins', async (route) => {
      const body = await (await route.fetch()).json();
      for (const plugin of body.plugins) plugin.apart = APART.includes(plugin.id);
      await json(route, body);
    });
    await page.route('**/api/v1/organizations/*/plugins', async (route) => {
      const answer = await route.fetch();
      const body = await answer.json();
      if (answer.ok()) body.missing = body.chosen.filter((id) => APART.includes(id) && !here.has(id));
      await json(route, body, answer.status());
    });
    await page.route('**/api/v1/organizations/*/plugins/*/download', async (route) => {
      asked += 1;
      const id = route.request().url().split('/').at(-2);
      const end = await new Promise((resolve) => { ends.push(resolve); });
      if (end) return json(route, { code: end }, 502);
      here.add(id);
      return route.fulfill({ status: 204 });
    });
    const end = async (code) => {
      for (let tries = 0; tries < 50 && ends.length === 0; tries += 1) await page.waitForTimeout(50);
      ends.shift()(code);
    };

    const row = (id) => page.locator(`.plugins li:has(input[name="${id}"])`);
    const says = async (id, text, what) => {
      const found = await row(id).getByText(text).waitFor({ timeout: 5000 }).then(() => true, () => false);
      check(found, `${name}: ${what}`);
    };
    const shot = async (what) => {
      const wide = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
      check(!wide, `${name}: ${what} does not scroll sideways`);
      await page.screenshot({ path: `${OUT}/downloads-${name}-${what}.png`, fullPage: true });
    };
    const save = page.getByRole('button', { name: t.save, exact: true });

    await page.goto(BASE);
    // Without loading the page again: what is downloading is of this visit.
    await page.locator('header a[href="/plugins"]').first().click();
    await says('github', t.onSave, 'an unchosen one says that it is downloaded when saving');
    await row('github').locator('label').click();
    await save.click();
    await says('github', t.running, 'it says that it is downloading');
    check(await row('github').locator('input').isChecked(), `${name}: it stays ticked`);
    await shot('running');
    // Leaving the page and coming back loses nothing.
    await page.goBack();
    await page.locator('.plugins').waitFor({ state: 'detached' });
    await page.goForward();
    await says('github', t.running, 'it is still downloading after leaving the page');

    await end('plugin_download_failed');
    await says('github', t.failed, 'a download that fails is told');
    await shot('failed');
    const again = page.getByRole('button', { name: `${t.again}: GitHub` });
    await again.click();
    check(await row('github').locator('input').isChecked(), `${name}: the button does not untick it`);
    check(await page.evaluate(() => document.activeElement.id) === 'program-github', `${name}: the keyboard stays in its line`);
    await end('plugin_not_trusted');
    await says('github', t.refused, 'what is not from Ceiba is told');
    await again.click();
    await end(null);
    await row('github').locator('.program:empty').waitFor({ state: 'attached' });
    check(true, `${name}: once here nothing is said`);
    check(asked === 3, `${name}: it was asked for three times (${asked})`);

    // Another version of the application: nothing is here any more.
    here.clear();
    await page.reload();
    await says('github', t.missing, 'after an update it is missing');
    await shot('missing');
    await page.getByRole('button', { name: `${t.download}: GitHub` }).click();
    await end(null);
    await row('github').locator('.program:empty').waitFor({ state: 'attached' });
    check(errors.length === 0, `${name}: no errors in the page ${errors.join(' | ')}`);
    await context.close();
  } finally {
    server.kill('SIGTERM');
    await new Promise((resolve) => { server.once('exit', resolve); });
    fs.rmSync(data, { recursive: true, force: true });
  }
}

(async () => {
  fs.mkdirSync(OUT, { recursive: true });
  const browser = await chromium.launch();
  await pass(browser, 'es', false);
  await pass(browser, 'en', true);
  await browser.close();
  console.log(failures.length === 0 ? 'everything works' : `${failures.length} failures`);
  process.exit(failures.length === 0 ? 0 : 1);
})();
