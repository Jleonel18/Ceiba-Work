// Browser smoke test of the AI plugin (E14-1 to E14-4, E14-8, D76, D81), on the mounted
// page against the real server, at the width of a computer (1280 × 800) and
// of a phone (390 × 844).
//
// It checks what the scenarios cannot: that the tab comes with its plugin,
// that a key pasted in the page is checked and sealed and nowhere in what
// the browser gets, that a question reaches the provider with the project of
// who asks and nothing of another one, that the Markdown of an answer loads
// nothing from outside, that an idea becomes an issue only when asked, and
// that nothing scrolls sideways. The provider is played by this script:
// nothing leaves the computer.
//
// Needs a server on a new, empty database, serving the built interface, that
// asks this script instead of the provider:
//
//   (cd apps/web && trunk build)
//   CEIBA_DATABASE_URL=postgres://… CEIBA_LISTEN=127.0.0.1:8080 \
//   CEIBA_WEB_DIR=apps/web/dist CEIBA_INSECURE_COOKIES=1 \
//   CEIBA_AI_API_URL=http://127.0.0.1:8098 \
//   CEIBA_SECRET_KEY=$(openssl rand -base64 32) cargo run -p ceiba-server
//   node apps/web/smoke/ai.js <folder for the screenshots>
//
// It founds the organization itself, so it runs once per database.
//
// Covers: E14-1, E14-2, E14-3, E14-4, E14-8
const http = require('node:http');
const { chromium } = require('playwright');

const BASE = process.env.CEIBA_SMOKE_BASE || 'http://127.0.0.1:8080';
const AI_PORT = Number(process.env.CEIBA_SMOKE_AI_PORT || 8098);
const OUT = process.argv[2] || '.';
const failures = [];
const check = (ok, what) => { if (!ok) failures.push(what); console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`); };
const COMPUTER = { viewport: { width: 1280, height: 800 }, locale: 'es-ES', deviceScaleFactor: 2 };
const PHONE = { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, locale: 'en-US', deviceScaleFactor: 2 };
const PASSWORD = 'Clave-segura-1';
const KEY = 'sk-ant-prueba-0123456789';

// The provider, as far as the server asks it.
const provider = { asked: [], out: null };
const IDEAS = [
  { type: 'story', title: 'Guardar la tarjeta para la próxima compra', description: 'Como cliente\nquiero **guardar** mi tarjeta\npara pagar más rápido.' },
  { type: 'bug', title: 'El pago se cobra dos veces si se recarga', description: 'Pasa con conexiones lentas.' },
];
const SUMMARY = '## Cómo va\n\n**PC-1** está en marcha y **PC-2** sigue sin empezar.\n\n- Falta decidir la pasarela de pago.\n- Nadie tiene asignada PC-2.\n\n'
  + '| Tarea | Estado |\n|---|---|\n| PC-1 | En curso |\n| PC-2 | Por hacer |\n\n![x](https://fuera.example/pixel.png) <img src="https://fuera.example/otro.png">';
const fake = http.createServer((request, response) => {
  let body = '';
  request.on('data', (chunk) => { body += chunk; });
  request.on('end', () => {
    const answer = (status, value) => {
      response.writeHead(status, { 'content-type': 'application/json' });
      response.end(JSON.stringify(value));
    };
    const failed = (type, message) => ({ type: 'error', request_id: 'req_1', error: { type, message } });
    if (request.headers.authorization !== `Bearer ${KEY}`) return answer(401, failed('authentication_error', 'invalid'));
    if (provider.out) return answer(...provider.out);
    const asked = JSON.parse(body);
    // Only checks that the model answers with that key.
    if (asked.max_tokens === 1) return answer(200, { type: 'message', content: [], stop_reason: 'max_tokens' });
    provider.asked.push(asked);
    const question = JSON.stringify(asked.messages[asked.messages.length - 1]);
    const said = /encontrar historias/.test(question) ? { text: 'Dos que echo en falta:', ideas: IDEAS }
      : { text: /Resume PC-1|Sum up PC-1/.test(question) ? 'PC-1 trata de cobrar con tarjeta.' : SUMMARY, ideas: [] };
    return setTimeout(() => answer(200, {
      id: 'msg_1', type: 'message', role: 'assistant', model: asked.model,
      content: [{ type: 'text', text: JSON.stringify(said), citations: null }],
      stop_reason: 'end_turn', stop_sequence: null, usage: { input_tokens: 1, output_tokens: 1 },
    }), 400);
  });
});

(async () => {
  await new Promise((resolve) => { fake.listen(AI_PORT, '127.0.0.1', resolve); });
  const browser = await chromium.launch();
  const errors = [];
  const received = [];
  const outside = [];
  const api = `${BASE}/api/v1`;
  const open = async (options, username) => {
    const context = await browser.newContext(options);
    const r = await context.request.post(`${api}/sessions`, { data: { username, password: PASSWORD } });
    check(r.status() === 201, `${username} signs in (${r.status()})`);
    const page = await context.newPage();
    page.on('pageerror', (e) => errors.push(e.message));
    page.on('console', (m) => { if (/Content Security Policy/.test(m.text())) errors.push(m.text()); });
    page.on('request', (r) => { if (!r.url().startsWith(BASE) && !/^(data|blob):/.test(r.url())) outside.push(r.url()); });
    page.on('response', async (r) => {
      if (/\/ai$/.test(r.url()) && r.url().startsWith(api)) received.push(await r.text().catch(() => ''));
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
  const { page, request } = await open(COMPUTER, 'lucia.m');
  const create = async (name, key) => {
    const { project_id: id } = await (await request.post(`${org}/projects`, { data: { name, key, template: 'scrum', language: 'es' } })).json();
    for (let tries = 0; tries < 50; tries += 1) {
      if ((await request.get(`${org}/projects/${id}/workflow`)).ok()) break;
      await page.waitForTimeout(100);
    }
    return id;
  };
  const project = await create('Portal de clientes', 'PC');
  const other = await create('Nóminas', 'NOM');
  const add = async (where, title) => {
    const r = await request.post(`${org}/projects/${where}/issues`, { data: { type: 'task', title } });
    check(r.status() === 201, `«${title}» is created`);
  };
  await add(project, 'Pagar con tarjeta');
  await add(project, 'Corregir el pie');
  await add(other, 'Subir el sueldo');

  // Without the plugin there is no tab.
  const tab = page.locator('.ptabs a', { hasText: 'Asistente' });
  await page.goto(`${BASE}/projects/${project}`);
  await page.getByText('Pagar con tarjeta').first().waitFor();
  check(await tab.count() === 0, 'no tab without the plugin');
  await request.put(`${org}/plugins`, { data: { use: 'team', chosen: ['ai'], revision: 0 } });
  await page.reload();
  await tab.click();
  await page.waitForURL('**/ai');
  await page.locator('#ai-key').waitFor();
  await noSideways(page, 'connecting');
  await page.screenshot({ path: `${OUT}/ai-conectar.png`, fullPage: true });

  // A key that does not work says so in its field.
  const connect = page.getByRole('button', { name: 'Conectar', exact: true });
  await connect.click();
  check(await page.locator('#ai-key-msg .err').count() === 1, 'it asks for the key');
  await page.locator('#ai-key').fill('sk-ant-otra');
  await connect.click();
  await page.getByText('Claude no acepta esta clave').waitFor();
  await page.locator('#ai-key').fill(KEY);
  await connect.click();
  await page.getByText('IA conectada.').waitFor();
  check(/Claude Opus 5\.6/.test(await page.locator('.ai-model').innerText()), 'it says which model answers');
  await noSideways(page, 'the empty conversation');
  await page.screenshot({ path: `${OUT}/ai-vacio.png`, fullPage: true });

  // A question offered, with the project and nothing of the other one.
  await page.getByRole('button', { name: 'Resumir el proyecto' }).click();
  await page.locator('.ai-thinking').waitFor();
  await page.locator('.ai-answer table').waitFor();
  const sent = JSON.stringify(provider.asked[0]);
  check(sent.includes('Corregir el pie') && !sent.includes('Subir el sueldo'), 'it reads this project, and no other');
  check(provider.asked[0].model === 'claude-opus-5-6', 'the model chosen answers');
  check(await page.locator('.ai-answer img').count() === 0, 'an answer brings no pictures');
  await noSideways(page, 'an answer');
  await page.screenshot({ path: `${OUT}/ai-resumen.png`, fullPage: true });

  // Enter asks; the ideas are only that until one is created.
  await page.locator('#ai-question').fill('Ayúdame a encontrar historias');
  await page.locator('#ai-question').press('Enter');
  const ideas = page.locator('.ai-ideas > li');
  await ideas.first().waitFor();
  check(provider.asked[1].messages.length === 3, 'what was said goes with the question');
  const count = async () => (await (await request.get(`${org}/projects/${project}/issues`)).json()).issues.length;
  check(await ideas.count() === 2 && await count() === 2, 'the ideas create nothing');
  await ideas.first().getByRole('button', { name: 'Crear tarea' }).click();
  await ideas.first().getByText('Creada como PC-3').waitFor();
  check(await count() === 3, 'until one is created');
  await page.screenshot({ path: `${OUT}/ai-ideas.png`, fullPage: true });

  // From the panel of an issue.
  await page.locator('.ptabs a', { hasText: 'Tablero' }).click();
  await page.getByText('Pagar con tarjeta').first().click();
  const summarize = page.getByRole('button', { name: 'Resumir con IA' });
  await summarize.waitFor();
  await page.screenshot({ path: `${OUT}/ai-tarea.png` });
  await summarize.click();
  await page.getByText('PC-1 trata de cobrar con tarjeta.').waitFor();
  check(page.url().endsWith('/ai'), 'it leads to the tab');

  // The provider fails: it is told, and the question stays.
  provider.out = [402, { type: 'error', request_id: 'req_1', error: { type: 'billing_error', message: 'pay' } }];
  await page.locator('#ai-question').fill('¿Y ahora?');
  await page.getByRole('button', { name: 'Preguntar', exact: true }).click();
  await page.getByText('La cuenta de la IA no tiene saldo.').waitFor();
  check(await page.locator('#ai-question').inputValue() === '¿Y ahora?', 'the question is not lost');
  await page.screenshot({ path: `${OUT}/ai-sin-saldo.png` });
  provider.out = null;

  // From a phone, in English.
  const phone = (await open(PHONE, 'lucia.m')).page;
  await phone.goto(`${BASE}/projects/${project}/ai`);
  await phone.getByRole('button', { name: 'Sum up the project' }).tap();
  await phone.locator('.ai-answer table').waitFor();
  await noSideways(phone, 'an answer on a phone');
  await phone.screenshot({ path: `${OUT}/ai-telefono.png`, fullPage: true });

  // Its settings: another model without the key, and disconnecting.
  await page.getByRole('button', { name: 'Ajustes de la IA' }).click();
  await page.locator('#ai-model').selectOption('fast');
  await noSideways(page, 'the settings');
  await page.screenshot({ path: `${OUT}/ai-ajustes.png`, fullPage: true });
  // Another provider asks for its own key: the one stored goes to no other.
  const help = page.locator('#ai-key-msg');
  const label = page.locator('label[for="ai-key"]');
  check(/en blanco/.test(await help.innerText()), 'the key it has may stay');
  await page.locator('#ai-key').fill('sk-ant-a-medias');
  for (const [id, name, company, model, site] of [
    ['openai', 'OpenAI', 'OpenAI', 'GPT-6 Luna', 'https://platform.openai.com/api-keys'],
    ['gemini', 'Gemini', 'Google', 'Gemini 3.5 Flash-Lite', 'https://aistudio.google.com/apikey'],
    ['deepseek', 'DeepSeek', 'DeepSeek', 'DeepSeek Flash', 'https://platform.deepseek.com/api_keys'],
  ]) {
    await page.locator('#ai-provider').selectOption(id);
    check(await label.textContent() === `Clave de API de ${name}`, `${name}: it asks for its key`);
    check(await page.locator('#ai-key').inputValue() === '', `${name}: without what was typed for another`);
    check((await page.locator('#ai-terms').innerText()).includes(`se envían a ${company},`), `${name}: it says who receives it`);
    check((await page.locator('#ai-model option:checked').innerText()).includes(`(${model})`), `${name}: with its models`);
    check(await page.locator('.ai .new-token').getAttribute('href') === site, `${name}: and where its keys are`);
    await noSideways(page, `the settings with ${name}`);
    await page.screenshot({ path: `${OUT}/ai-${id}.png`, fullPage: true });
  }
  const wide = page.viewportSize();
  await page.setViewportSize({ width: 375, height: 812 });
  await noSideways(page, 'the providers on a phone');
  await page.screenshot({ path: `${OUT}/ai-proveedor-telefono.png`, fullPage: true });
  await page.setViewportSize(wide);
  const connects = [];
  page.on('request', (r) => { if (r.method() === 'PUT' && /\/ai$/.test(r.url())) connects.push(r.postDataJSON()); });
  await page.getByRole('button', { name: 'Guardar', exact: true }).click();
  await page.locator('#ai-key-msg .err').waitFor();
  check(connects.length === 0, 'without its key nothing is sent');
  await page.locator('#ai-provider').selectOption('claude');
  await page.getByRole('button', { name: 'Guardar', exact: true }).click();
  await page.locator('.ai-model', { hasText: 'Claude Haiku 5.5' }).waitFor();
  check(connects.length === 1 && connects[0].provider === 'claude' && !('key' in connects[0]), 'the provider goes with the model');
  check(await page.locator('.ai-said > li').count() === 3, 'the conversation goes on');
  await page.getByRole('button', { name: 'Ajustes de la IA' }).click();
  await page.getByRole('button', { name: 'Desconectar', exact: true }).click();
  await page.getByText('¿Desconectarla?').waitFor();
  await page.getByRole('button', { name: 'Desconectar', exact: true }).click();
  await page.getByText('IA desconectada.').waitFor();
  const now = await (await request.get(`${org}/ai`)).json();
  check(now.on && now.model === null && now.provider === null, 'and disconnected');

  check(received.length > 5 && !received.some((text) => text.includes(KEY)), 'the key never comes back');
  check(outside.length === 0, `the page asks nothing outside (${outside.join('; ')})`);
  check(errors.length === 0, `no page errors (${errors.join('; ')})`);
  await browser.close();
  fake.close();
  console.log(failures.length ? `\n${failures.length} FAILED` : '\nall ok');
  process.exit(failures.length ? 1 : 0);
})().catch((e) => { console.error(e); process.exit(1); });
