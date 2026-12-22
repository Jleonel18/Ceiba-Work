// Browser smoke test of the email plugin (E15-1, E15-2, E15-3, D75), on the
// mounted page against the real server, at the width of a computer
// (1280 × 800) and of a phone (390 × 844).
//
// It checks what the scenarios cannot: that what nobody read in the bell
// really leaves the server by SMTP, that the link of the email opens the
// issue in the browser, also after signing in, that «Mi cuenta» decides
// whether it arrives and in which language, and that nothing scrolls
// sideways. The mail server is played by this script: nothing leaves the
// computer.
//
// Needs a server on a new, empty database, serving the built interface, that
// sends through this script:
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 \
//   CEIBA_SMTP_URL='smtp://127.0.0.1:8025?tls=none' \
//   CEIBA_MAIL_FROM='Ceiba <avisos@example.com>' \
//   CEIBA_PUBLIC_URL=http://127.0.0.1:8080 cargo run -p ceiba-server
//   CEIBA_SMOKE_DATABASE_URL=postgres://… node apps/web/smoke/correo.js <folder for the screenshots>
//
// An email waits 5 minutes. With CEIBA_SMOKE_DATABASE_URL, the database of
// that server, the script shortens the wait there with `psql`; without it, it
// waits.
//
// It founds the organization itself, so it runs once per database.
//
// Covers: E15-1, E15-2, E15-3
const net = require('node:net');
const { execFileSync } = require('node:child_process');
const { chromium } = require('playwright');

const BASE = process.env.CEIBA_SMOKE_BASE || 'http://127.0.0.1:8080';
const SMTP_PORT = Number(process.env.CEIBA_SMOKE_SMTP_PORT || 8025);
const DATABASE = process.env.CEIBA_SMOKE_DATABASE_URL;
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };
const COMPUTER = { viewport: { width: 1280, height: 800 }, locale: 'es-ES', deviceScaleFactor: 2 };
const PHONE = { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, locale: 'en-US', deviceScaleFactor: 2 };
const PASSWORD = 'Clave-segura-1';

// The mail server, as far as the server talks to it.
const inbox = [];
const mail = net.createServer((socket) => {
  let pending = '';
  let message = null;
  let to = '';
  const say = (text) => socket.write(`${text}\r\n`);
  say('220 prueba');
  socket.on('error', () => {});
  socket.on('data', (data) => {
    pending += data.toString('latin1');
    for (let end = pending.indexOf('\r\n'); end >= 0; end = pending.indexOf('\r\n')) {
      const line = pending.slice(0, end);
      pending = pending.slice(end + 2);
      if (message !== null) {
        if (line === '.') { inbox.push({ to, ...read(message) }); message = null; say('250 ok'); }
        else message.push(line.replace(/^\./, ''));
      } else if (/^RCPT TO:/i.test(line)) { to = line.slice(8).replace(/[<>]/g, ''); say('250 ok'); }
      else if (/^DATA/i.test(line)) { message = []; say('354 go'); }
      else if (/^QUIT/i.test(line)) { say('221 bye'); socket.end(); }
      else say('250 ok');
    }
  });
});

// A message, decoded: its headers as they came and its text.
function read(lines) {
  const cut = lines.indexOf('');
  const head = lines.slice(0, cut).join('\n').replace(/\n\s+/g, ' ');
  const raw = lines.slice(cut + 1).join('\n');
  let body = Buffer.from(raw, 'latin1');
  if (/^content-transfer-encoding: base64/im.test(head)) body = Buffer.from(raw, 'base64');
  if (/^content-transfer-encoding: quoted-printable/im.test(head)) {
    const text = raw.replace(/=\n/g, '').replace(/=([0-9A-F]{2})/g, (_, hex) => String.fromCharCode(parseInt(hex, 16)));
    body = Buffer.from(text, 'latin1');
  }
  return { head, body: body.toString('utf8') };
}

(async () => {
  await new Promise((resolve) => { mail.listen(SMTP_PORT, '127.0.0.1', resolve); });
  const browser = await chromium.launch();
  const errors = [];
  const api = `${BASE}/api/v1`;
  const open = async (options, username) => {
    const context = await browser.newContext(options);
    const page = await context.newPage();
    page.on('pageerror', (e) => errors.push(e.message));
    page.on('console', (m) => { if (/Content Security Policy/.test(m.text())) errors.push(m.text()); });
    if (username) {
      const r = await context.request.post(`${api}/sessions`, { data: { username, password: PASSWORD } });
      check(r.status() === 201, `${username} signs in (${r.status()})`);
    }
    return { page, request: context.request };
  };
  const noSideways = async (page, what) => {
    const wide = await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
    check(!wide, `${what}: the page does not scroll sideways`);
  };
  // Waits until something is true, and says whether it was.
  const until = async (test, millis) => {
    for (const end = Date.now() + millis; Date.now() < end;) {
      if (await test()) return true;
      await new Promise((resolve) => { setTimeout(resolve, 200); });
    }
    return false;
  };
  const hurry = () => {
    // `psql` comes with PostgreSQL.
    if (DATABASE) execFileSync('psql', [DATABASE, '-qc', 'UPDATE notification SET relay_at = occurred_at WHERE relay_at IS NOT NULL']);
  };

  const none = (await open(COMPUTER)).request;
  const founded = await (await none.post(`${api}/organizations`, { data: {
    organization_name: 'Taller Norte', username: 'lucia.m', email: 'lucia@example.com', password: PASSWORD,
  } })).json();
  const org = `${api}/organizations/${founded.organization_id}`;
  const lucia = await open(COMPUTER, 'lucia.m');
  const { team_code: code } = await (await lucia.request.get(`${org}/team-code`)).json();
  const joined = await none.post(`${api}/accounts`, { data: {
    team_code: code, username: 'marta', email: 'marta@example.com', password: PASSWORD,
  } });
  check(joined.status() === 201, `marta registers (${joined.status()})`);
  const marta = await open(COMPUTER, 'marta');
  const { page } = marta;

  // Without the plugin there is nothing about emails.
  const section = page.locator('section', { has: page.locator('#emails-title') });
  await page.goto(`${BASE}/account`);
  await page.locator('#password-title').waitFor();
  await page.waitForTimeout(500);
  check(await section.count() === 0, 'no section without the plugin');

  await lucia.request.put(`${org}/plugins`, { data: { use: 'team', chosen: [], revision: 0 } });
  await lucia.page.goto(`${BASE}/plugins`);
  await lucia.page.locator('.plugin', { hasText: 'Correo' }).click();
  const saved = lucia.page.waitForResponse((r) => r.request().method() === 'PUT' && r.url().endsWith('/plugins'));
  await lucia.page.getByRole('button', { name: 'Guardar', exact: true }).click();
  const choice = await (await saved).json();
  check(['email', 'notifications'].every((id) => choice.chosen.includes(id)), `email brings the bell (${choice.chosen})`);
  await lucia.page.screenshot({ path: `${OUT}/correo-plugins.png`, fullPage: true });

  await page.reload();
  await section.waitFor();
  check(await section.getByText('Recibir correos en marta@example.com').count() === 1, 'it says to which address');
  check(await section.locator('input[type=checkbox]').isChecked(), 'they are wanted at first');
  check(await section.locator('.notice').count() === 0, 'nothing stands in the way');
  await noSideways(page, '«Mi cuenta»');
  await page.screenshot({ path: `${OUT}/correo-cuenta.png`, fullPage: true });

  // Something that is marta's, and that she does not read.
  const { project_id: project } = await (await lucia.request.post(`${org}/projects`, { data: {
    name: 'Portal de clientes', key: 'PC', template: 'scrum', language: 'es',
  } })).json();
  const people = await (await lucia.request.get(`${org}/members`)).json();
  const martaId = people.members.find((one) => one.username === 'marta').account_id;
  const inside = await lucia.request.post(`${org}/projects/${project}/members`, { data: { account_id: martaId, role: 'member' } });
  check(inside.status() === 201, `marta is in the project (${inside.status()})`);
  const issues = `${org}/projects/${project}/issues`;
  await until(async () => (await lucia.request.get(`${org}/projects/${project}/workflow`)).ok(), 5000);
  const assign = async (title) => {
    const made = await lucia.request.post(issues, { data: { type: 'task', title } });
    const { issue_id: issue, id, revision } = await made.json();
    const given = await lucia.request.put(`${issues}/${issue || id}`, { data: { revision, title, assignee_id: martaId } });
    check(given.ok(), `«${title}» is assigned to marta (${given.status()})`);
    return issue || id;
  };
  const told = (count) => until(async () => {
    const bell = await (await marta.request.get(`${org}/notifications`)).json();
    return bell.notifications.length === count;
  }, 10000);

  const issue = await assign('Pagar con tarjeta');
  check(await told(1), 'the bell tells it');
  hurry();
  check(await until(() => inbox.length === 1, DATABASE ? 25000 : 360000), 'the email leaves');
  const first = inbox[0] || { to: '', head: '', body: '' };
  check(first.to === 'marta@example.com', `to marta (${first.to})`);
  check(/^from: .*avisos@example\.com/im.test(first.head), 'from the address of the server');
  check(first.body.includes('lucia.m te asignó PC-1 «Pagar con tarjeta»'), 'it tells what happened, in Spanish');
  const link = `${BASE}/projects/${project}/issues/${issue}`;
  check(first.body.includes(link), 'with the link of the issue');

  // The link, with the session open and without it.
  await page.goto(link);
  await page.locator('.issue-panel', { hasText: 'Pagar con tarjeta' }).first().waitFor();
  check(new URL(page.url()).pathname === `/projects/${project}`, 'the link opens the issue on its board');
  await page.screenshot({ path: `${OUT}/correo-enlace.png` });
  const phone = await open(PHONE);
  await phone.page.goto(link);
  await phone.page.locator('input[autocomplete=username]').fill('marta');
  await phone.page.locator('input[type=password]').fill(PASSWORD);
  await phone.page.locator('input[type=password]').press('Enter');
  await phone.page.locator('.issue-panel', { hasText: 'Pagar con tarjeta' }).first().waitFor();
  check(true, 'without a session, it opens after signing in');

  // In English, chosen on the phone.
  const there = phone.page.locator('section', { has: phone.page.locator('#emails-title') });
  await phone.page.goto(`${BASE}/account`);
  await there.locator('.choice', { hasText: 'English' }).click();
  await there.getByText('Saved', { exact: true }).waitFor();
  await noSideways(phone.page, 'the phone');
  await there.scrollIntoViewIfNeeded();
  await phone.page.screenshot({ path: `${OUT}/correo-movil.png`, fullPage: true });
  await assign('Corregir el pie');
  check(await told(2), 'the bell tells the second');
  hurry();
  check(await until(() => inbox.length === 2, DATABASE ? 25000 : 360000), 'the second email leaves');
  const second = inbox[1] || { body: '' };
  check(second.body.includes('lucia.m assigned you PC-2'), 'in English');
  check(!second.body.includes('PC-1'), 'and does not tell the first again');

  // Not wanted: nothing arrives, also after another look of the task.
  await there.locator('.plugin').click();
  await there.getByText('Saved', { exact: true }).waitFor();
  check(await there.locator('.choice').count() === 0, 'without emails there is no language to choose');
  await assign('Traducir la portada');
  check(await told(3), 'the bell still tells it');
  hurry();
  await page.waitForTimeout(DATABASE ? 17000 : 330000);
  check(inbox.length === 2, `no more emails (${inbox.length})`);
  await page.goto(`${BASE}/account`);
  await section.waitFor();
  check(!await section.locator('input[type=checkbox]').isChecked(), 'the choice stays');

  check(errors.length === 0, `no errors in the page ${errors.join(' | ')}`);
  await browser.close();
  mail.close();
  console.log(failures.length ? `${failures.length} failure(s)` : 'all ok');
  process.exit(failures.length ? 1 : 0);
})().catch((error) => { console.error(error); process.exit(1); });
