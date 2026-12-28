// Browser smoke test of the local desktop mode (E13-1, D63): the real
// interface and local API, served by a small process instead of Tauri.
//
// Each pass gets a new data directory. It sets up a workspace, creates a
// Scrum project, two issues and a sprint, plans one issue, starts the sprint,
// and drags the card to In progress. It then tries the server-only routes of
// the interface, stops the process with SIGTERM and checks that it shuts
// down in order (by itself, with status 0), restarts it with the same
// database and checks that the project and its work survived.
//
// Two passes: Spanish at 1280 × 800 with a mouse, and English at 390 × 844
// with a finger through CDP touch input. Each pass checks the first launch,
// hidden server-only controls, horizontal overflow, page and CSP errors, and
// refused API writes. Each pass also checks that every API response carries
// its own `X-Request-Id` and that a forced server failure (a SQLite trigger
// that aborts a comment insert) shows its code on screen, with the same id
// written next to the error in the logs (E19-2, E19-3, D64).
//
//   (cd apps/web && trunk build)
//   cargo build -p ceiba-wiring --example local_desktop
//   node apps/web/smoke/local.js <folder for the screenshots>
//
// Covers: E11-4, E13-1
const { chromium } = require("playwright");
const { until } = require("./until");
const { DatabaseSync } = require("node:sqlite");
const fs = require("node:fs/promises");
const fsSync = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { spawn } = require("node:child_process");

const ROOT = path.resolve(__dirname, "../../..");
const BIN = path.resolve(
  process.env.CEIBA_LOCAL_BIN ||
    path.join(ROOT, "target/debug/examples/local_desktop"),
);
const WEB_DIR = path.join(ROOT, "apps/web/dist");
const LISTEN = process.env.CEIBA_LISTEN || "127.0.0.1:8090";
const BASE = new URL(`http://${LISTEN}`).origin;
const OUT = path.resolve(process.argv[2] || ".");
const failures = [];
const check = (ok, what) => {
  if (!ok) failures.push(what);
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
};
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

// The processes and data directories alive right now, so that stopping the
// smoke itself (Ctrl-C, a CI timeout) still stops the process and removes
// the directory: the port is fixed, and a process left behind would break
// the next run.
const running = new Set();
const directories = new Set();
function abandon(signal) {
  for (const child of running) child.kill("SIGTERM");
  for (const directory of directories)
    fsSync.rmSync(directory, { recursive: true, force: true });
  process.exit(signal === "SIGINT" ? 130 : 143);
}
process.once("SIGINT", abandon);
process.once("SIGTERM", abandon);
process.once("exit", () => {
  for (const child of running) child.kill("SIGKILL");
});

const TEXTS = {
  es: {
    useTitle: "¿Cómo vas a usar Ceiba?",
    personal: "Solo para mí",
    team: "En equipo",
    back: "← Atrás",
    goOn: "Continuar",
    assistant: "Asistente",
    plugins: "Plugins",
    workspaceTitle: "Empieza a trabajar en esta computadora",
    orgName: "Nombre de la organización",
    username: "Nombre de usuario",
    email: "Correo",
    password: "Contraseña",
    start: "Empezar",
    noProjectsTitle: "Todavía no tienes proyectos.",
    noProjectsDetail: "Crea el primero para empezar.",
    joinWithCode: "Unirme con un código",
    organization: "Organización",
    account: "Mi cuenta",
    signOut: "Cerrar sesión",
    createProject: "Crear proyecto",
    open: "Abrir",
    name: "Nombre",
    newIssue: "Nueva tarea",
    board: "Tablero",
    backlog: "Backlog",
    sprints: "Sprints",
    list: "Lista",
    versions: "Versiones",
    timeline: "Cronograma",
    members: "Miembros",
    createSprint: "Crear sprint",
    startSprintButton: "Iniciar",
    startSprint: "Iniciar sprint",
    edit: "Editar",
    save: "Guardar",
    code: "Código",
    todo: "Por hacer",
    doing: "En curso",
  },
  en: {
    useTitle: "How will you use Ceiba?",
    personal: "Just me",
    team: "With a team",
    back: "← Back",
    goOn: "Continue",
    assistant: "Assistant",
    plugins: "Plugins",
    workspaceTitle: "Start working on this computer",
    orgName: "Organization name",
    username: "Username",
    email: "Email",
    password: "Password",
    start: "Start",
    noProjectsTitle: "You don't have any projects yet.",
    noProjectsDetail: "Create the first one to begin.",
    joinWithCode: "Join with a code",
    organization: "Organization",
    account: "My account",
    signOut: "Sign out",
    createProject: "Create project",
    open: "Open",
    name: "Name",
    newIssue: "New issue",
    board: "Board",
    backlog: "Backlog",
    sprints: "Sprints",
    list: "List",
    versions: "Versions",
    timeline: "Timeline",
    members: "Members",
    createSprint: "Create sprint",
    startSprintButton: "Start",
    startSprint: "Start sprint",
    edit: "Edit",
    save: "Save",
    code: "Code",
    todo: "To do",
    doing: "In progress",
  },
};

const PASSES = [
  { lang: "es", device: "computer", project: "Proyecto local" },
  { lang: "en", device: "phone", project: "Local project" },
];

const contextOptions = (lang, device) =>
  device === "phone"
    ? {
        viewport: { width: 390, height: 844 },
        isMobile: true,
        hasTouch: true,
        locale: lang === "es" ? "es-MX" : "en-US",
      }
    : {
        viewport: { width: 1280, height: 800 },
        locale: lang === "es" ? "es-ES" : "en-GB",
      };

const column = (page, name) => page.locator(`.kcol[aria-label^="${name}"]`);
const keysOf = (page, name) =>
  column(page, name).locator(".card .key").allInnerTexts();
const card = (page, key) => page.locator(`.card[aria-label^="${key} "]`);
const backlogOpen = (page, key) =>
  page.locator(
    `.backlog-row:has(.backlog-open[aria-label^="${key} "]) .backlog-open`,
  );

const pending = new WeakMap();
function track(page) {
  pending.set(page, 0);
  const api = (request) => request.url().includes("/api/");
  page.on("request", (request) => {
    if (api(request)) pending.set(page, pending.get(page) + 1);
  });
  const done = (request) => {
    if (api(request)) pending.set(page, pending.get(page) - 1);
  };
  page.on("requestfinished", done);
  page.on("requestfailed", done);
}

async function quiet(page) {
  await page.waitForLoadState("networkidle");
  for (let calm = 0, waited = 0; calm < 3 && waited < 15000; waited += 100) {
    await page.waitForTimeout(100);
    calm = (pending.get(page) || 0) === 0 ? calm + 1 : 0;
  }
}

async function noSideways(page, what) {
  const wide = await page.evaluate(
    () => document.documentElement.scrollWidth > window.innerWidth,
  );
  check(!wide, `${what}: the page does not scroll sideways`);
}

async function mouseDrag(page, from, to) {
  const bounds = await from.boundingBox();
  const x = bounds.x + bounds.width / 2;
  const y = bounds.y + Math.min(bounds.height / 2, 24);
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x, y + 8, { steps: 2 });
  await page.mouse.move(to.x, to.y, { steps: 12 });
  await page.mouse.up();
}

async function touchDrag(page, from, to) {
  const cdp = await page.context().newCDPSession(page);
  const touch = (type, points) =>
    cdp.send("Input.dispatchTouchEvent", { type, touchPoints: points });
  const bounds = await from.boundingBox();
  const x = bounds.x + bounds.width / 2;
  const y = bounds.y + Math.min(bounds.height / 2, 24);
  await touch("touchStart", [{ x, y, id: 1 }]);
  await page.waitForTimeout(400);
  for (let i = 1; i <= 10; i += 1) {
    await touch("touchMove", [
      { x: x + ((to.x - x) * i) / 10, y: y + ((to.y - y) * i) / 10, id: 1 },
    ]);
  }
  await touch("touchEnd", []);
  await cdp.detach();
  await page.waitForTimeout(400);
}

async function dragCard(page, device, key, destination) {
  await card(page, key).evaluate((element) =>
    element
      .closest(".kcol")
      .scrollIntoView({
        inline: "start",
        block: "nearest",
        behavior: "instant",
      }),
  );
  const targetColumn = await column(page, destination).boundingBox();
  const board = await page.locator(".kanban").boundingBox();
  const edge = board.x + board.width - 48;
  const target = {
    x:
      (targetColumn.x + Math.min(edge, targetColumn.x + targetColumn.width)) /
      2,
    y: targetColumn.y + 90,
  };
  check(
    target.x > targetColumn.x + 2 && target.x < edge - 2,
    `${device}: drag target is inside «${destination}»`,
  );
  if (device === "phone") await touchDrag(page, card(page, key), target);
  else await mouseDrag(page, card(page, key), target);
  await until(
    page,
    () =>
      !document.querySelector(".card.waiting") &&
      !document.querySelector(".kanban.dragging"),
    undefined,
    { what: "the drag to finish" },
  );
  await quiet(page);
}

function startServer(dataDir) {
  const child = spawn(BIN, [], {
    env: {
      ...process.env,
      CEIBA_DATA_DIR: dataDir,
      CEIBA_WEB_DIR: WEB_DIR,
      CEIBA_LISTEN: LISTEN,
    },
    stdio: ["ignore", "pipe", "pipe"],
  });
  running.add(child);
  child.once("exit", () => running.delete(child));
  let stdout = "";
  let stderr = "";
  const ready = new Promise((resolve, reject) => {
    const timer = setTimeout(
      () => reject(new Error(`server did not print "listening on": ${stderr}`)),
      15000,
    );
    const finish = (error) => {
      clearTimeout(timer);
      if (error) reject(error);
      else resolve();
    };
    child.stdout.on("data", (chunk) => {
      stdout += chunk.toString();
      const line = stdout
        .split("\n")
        .find((entry) => entry.includes("listening on"));
      if (line) {
        console.log(line.trim());
        clearTimeout(timer);
        resolve(line.slice(line.indexOf("listening on") + "listening on".length).trim());
      }
    });
    child.stderr.on("data", (chunk) => {
      stderr += chunk.toString();
    });
    child.once("error", (error) =>
      finish(new Error(`could not start ${BIN}: ${error.message}`)),
    );
    child.once("exit", (code, signal) => {
      if (!stdout.includes("listening on"))
        finish(
          new Error(
            `server exited before listening (${code ?? signal}): ${stderr}`,
          ),
        );
    });
  });
  return { child, ready, stderr: () => stderr };
}

function executeSqlite(dataDir, statement) {
  const database = new DatabaseSync(path.join(dataDir, "ceiba.db"));
  try {
    database.exec(statement);
  } finally {
    database.close();
  }
}

const isCommentPost = (request) =>
  request.method() === "POST" &&
  new URL(request.url()).pathname.endsWith("/comments");

function waitForExit(child, timeout) {
  if (child.exitCode !== null || child.signalCode !== null || !child.pid)
    return Promise.resolve(true);
  return new Promise((resolve) => {
    const timer = setTimeout(() => {
      child.removeListener("exit", onExit);
      resolve(false);
    }, timeout);
    const onExit = () => {
      clearTimeout(timer);
      resolve(true);
    };
    child.once("exit", onExit);
  });
}

// Stops the process with SIGTERM, as the operating system does, and says
// whether it shut down in order: out of its own accord and with status 0.
// Only if it ignores SIGTERM for 5 s is it killed.
async function stopServer(server) {
  if (!server || !server.child.pid)
    return { graceful: false, how: "was not running" };
  const { child } = server;
  const status = () => child.exitCode ?? child.signalCode;
  if (child.exitCode !== null || child.signalCode !== null)
    return { graceful: false, how: `had already exited (${status()})` };
  child.kill("SIGTERM");
  if (await waitForExit(child, 5000))
    return {
      graceful: child.exitCode === 0,
      how: `exited with ${status()} after SIGTERM`,
    };
  child.kill("SIGKILL");
  await waitForExit(child, 2000);
  return { graceful: false, how: "ignored SIGTERM for 5 s and was killed" };
}

function watch(page, errors, refused, expectedFailure, tag) {
  track(page);
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("console", (message) => {
    if (/Content Security Policy/i.test(message.text()))
      errors.push(message.text());
  });
  const apiResponses = [];
  const badIds = [];
  const responseChecks = [];
  page.on("request", (request) => {
    if (expectedFailure.active && isCommentPost(request))
      expectedFailure.request = request;
  });
  page.on("response", (response) => {
    const request = response.request();
    const url = new URL(response.url());
    if (url.pathname.startsWith("/api/")) {
      const header = response.headers()["x-request-id"];
      const entry = {
        method: request.method(),
        path: url.pathname,
        status: response.status(),
        header,
      };
      apiResponses.push(entry);
      if (!/^[0-9a-f]{32}$/.test(header || "") || header === "0".repeat(32)) {
        badIds.push(
          `${entry.method} ${entry.path} ${entry.status} header=${header ?? "<missing>"}`,
        );
      }
      const contentType = (response.headers()["content-type"] || "")
        .split(";")[0]
        .trim()
        .toLowerCase();
      if (entry.status >= 400 && contentType === "application/problem+json") {
        responseChecks.push(
          (async () => {
            try {
              const body = await response.json();
              if (body.request_id !== header) {
                badIds.push(
                  `${entry.method} ${entry.path} ${entry.status} header=${header ?? "<missing>"} body request_id=${body.request_id ?? "<missing>"}`,
                );
              }
            } catch {
              // Some responses cannot be read after they arrive; their header is still checked.
            }
          })(),
        );
      }
    }
    if (
      request.method() !== "GET" &&
      url.pathname.startsWith("/api/") &&
      response.status() >= 400 &&
      !(
        expectedFailure.active &&
        response.status() === 500 &&
        request === expectedFailure.request
      )
    ) {
      refused.push(`${request.method()} ${url.pathname} ${response.status()}`);
    }
  });
  return async () => {
    await Promise.all(responseChecks);
    const issues = [
      ...(apiResponses.length === 0 ? ["no API responses were seen"] : []),
      ...badIds,
    ];
    check(
      apiResponses.length > 0 && badIds.length === 0,
      `${tag}: every API response carries X-Request-Id (${apiResponses.length} responses)${issues.length ? ` (${issues.join("; ")})` : ""}`,
    );
    const ids = apiResponses.map((entry) => entry.header);
    check(
      new Set(ids).size === ids.length,
      `${tag}: every API response has its own X-Request-Id`,
    );
  };
}

async function noServerControls(page, T, tag) {
  for (const label of [T.joinWithCode, T.organization, T.account, T.signOut]) {
    check(
      (await page.getByText(label, { exact: true }).count()) === 0,
      `${tag}: no «${label}» control`,
    );
  }
}

async function directRoute(page, url, expectedPath, tag) {
  await page.goto(url);
  await until(
    page,
    (expected) => window.location.pathname === expected,
    expectedPath,
    { timeout: 15000, what: `${url} to end at ${expectedPath}` },
  );
  await quiet(page);
  check(
    (await page.locator("#username").count()) === 0,
    `${tag}: server-only route does not show sign-in`,
  );
  check(
    !page.url().includes("/login"),
    `${tag}: route ends at ${expectedPath}, not login`,
  );
}

async function walk(browser, pass) {
  const { lang, device, project: projectName } = pass;
  const tag = `${lang}-${device}`;
  const T = TEXTS[lang];
  const shot = (page, name) =>
    page.screenshot({
      path: path.join(OUT, `local-${tag}-${name}.png`),
      fullPage: true,
    });
  const errors = [];
  const refused = [];
  const expectedFailure = { active: false, request: null };
  let checkApiResponses;
  let dataDir;
  let context;
  let server;

  try {
    dataDir = await fs.mkdtemp(path.join(os.tmpdir(), "ceiba-local-"));
    directories.add(dataDir);
    context = await browser.newContext(contextOptions(lang, device));
    const page = await context.newPage();
    await page.addInitScript(() => {
      const marker = "ceiba-local-smoke-horizontal-scroll";
      window.__horizontalScroll = sessionStorage.getItem(marker) === "true";
      window.setInterval(() => {
        if (
          document.documentElement &&
          document.documentElement.scrollWidth > window.innerWidth
        ) {
          window.__horizontalScroll = true;
          sessionStorage.setItem(marker, "true");
        }
      }, 100);
    });
    checkApiResponses = watch(page, errors, refused, expectedFailure, tag);
    server = startServer(dataDir);
    const address = await server.ready;
    check(address === BASE, `${tag}: the process listens on ${BASE} (${address})`);
    await page.goto(`${BASE}/`);
    // The questions first (E11-4): a team needs a server, one person goes on.
    await page
      .getByText(T.useTitle, { exact: true })
      .waitFor({ timeout: 15000 });
    await noSideways(page, `${tag} questions`);
    await shot(page, "00-questions-use");
    await page.getByRole("button", { name: T.team }).click();
    await page.locator(".server-guide").waitFor();
    await noSideways(page, `${tag} a team needs a server`);
    await shot(page, "00-questions-server");
    await page.getByRole("button", { name: T.back, exact: true }).click();
    await page.getByRole("button", { name: T.personal }).click();
    const boxes = page.locator(".plugin input");
    await boxes.first().waitFor();
    check(
      same(
        await boxes.evaluateAll((all) =>
          all.map((box) => [box.name, box.checked]),
        ),
        [
          ["github", false],
          ["ai", false],
        ],
      ),
      `${tag}: one person is not offered the plugins of a team`,
    );
    await page.locator(".plugin input[name=ai]").check();
    await noSideways(page, `${tag} plugins`);
    await shot(page, "00-questions-plugins");
    await page.getByRole("button", { name: T.goOn, exact: true }).click();
    await page
      .getByText(T.workspaceTitle, { exact: true })
      .waitFor({ timeout: 15000 });
    check(
      (await page.getByLabel(T.orgName, { exact: true }).count()) === 1,
      `${tag}: first launch has the organization name field`,
    );
    check(
      (await page.getByLabel(T.username, { exact: true }).count()) === 1,
      `${tag}: first launch has the username field`,
    );
    check(
      (await page
        .locator('input[type="email"], input[type="password"]')
        .count()) === 0,
      `${tag}: first launch has no email or password field`,
    );
    check(
      (await page.getByLabel(T.email, { exact: true }).count()) === 0 &&
        (await page.getByLabel(T.password, { exact: true }).count()) === 0,
      `${tag}: first launch has no email or password labels`,
    );
    await noSideways(page, `${tag} first launch`);
    await shot(page, "01-first-launch");

    await page.getByLabel(T.orgName, { exact: true }).fill("Local workspace");
    await page.getByLabel(T.username, { exact: true }).fill("local.owner");
    await page.getByRole("button", { name: T.start, exact: true }).click();
    await page.waitForURL("**/projects", { timeout: 15000 });
    await quiet(page);
    check(
      (await page.getByText(T.noProjectsTitle, { exact: true }).count()) === 1,
      `${tag}: empty projects list shows no_projects_local title`,
    );
    check(
      (await page.getByText(T.noProjectsDetail, { exact: true }).count()) === 1,
      `${tag}: empty projects list shows no_projects_local detail`,
    );
    await noServerControls(page, T, tag);
    await noSideways(page, `${tag} empty projects`);
    await shot(page, "02-empty-projects");

    await page
      .getByRole("button", { name: T.createProject, exact: true })
      .first()
      .click();
    const create = page.locator("dialog[open]");
    await create.getByLabel(T.name, { exact: true }).fill(projectName);
    const key = await create.locator("#key").inputValue();
    await create
      .getByRole("button", { name: T.createProject, exact: true })
      .click();
    await page.waitForURL(/\/projects\/[0-9a-f-]{36}$/i, { timeout: 15000 });
    const projectUrl = page.url();
    await page.waitForSelector(".kcol[data-status]", { timeout: 20000 });
    await quiet(page);
    const tabs = (await page.locator(".ptabs a").allInnerTexts()).map((text) =>
      text.trim(),
    );
    check(
      same(tabs, [T.board, T.backlog, T.list, T.sprints, T.versions, T.timeline, T.assistant, "Plugins"]),
      `${tag}: Scrum tabs are those of the core, the plugin chosen and the plugins (${tabs})`,
    );
    check(!tabs.includes(T.members), `${tag}: project has no members tab`);
    await noSideways(page, `${tag} project board`);

    const titles = ["Prepare local release", "Review local workflow"];
    for (const title of titles) {
      await page.getByRole("button", { name: T.newIssue, exact: true }).click();
      await page.locator("dialog[open] #issue-title-input").fill(title);
      await page.locator("dialog[open] button[type=submit]").click();
      await page.waitForSelector("dialog[open]", { state: "detached" });
    }
    await until(
      page,
      () => document.querySelectorAll(".card").length === 2,
      undefined,
      { timeout: 15000, what: "two cards" },
    );
    await quiet(page);
    const keys = await keysOf(page, T.todo);
    check(keys.length === 2, `${tag}: created two Scrum issues (${keys})`);
    await shot(page, "03-two-issues");

    const sprintName = `${key} Sprint 1`;
    await page.locator(".ptabs a", { hasText: T.sprints }).click();
    await quiet(page);
    await page
      .getByRole("button", { name: T.createSprint, exact: true })
      .click();
    await page.locator("dialog[open] #sprint-start").fill("2026-12-15");
    await page.locator("dialog[open] #sprint-end").fill("2026-12-28");
    await page.locator("dialog[open] button[type=submit]").click();
    await page.waitForSelector("dialog[open]", { state: "detached" });
    await quiet(page);
    check(
      (await page.locator(".sprint-card", { hasText: sprintName }).count()) ===
        1,
      `${tag}: created ${sprintName}`,
    );

    await page.locator(".ptabs a", { hasText: T.board }).click();
    await quiet(page);
    await card(page, keys[0]).click();
    await page.getByRole("button", { name: T.edit, exact: true }).click();
    await page.locator("#edit-sprint").selectOption({ label: sprintName });
    await page
      .locator("dialog[open]")
      .getByRole("button", { name: T.save, exact: true })
      .click();
    await quiet(page);
    check(
      (await page.locator(".issue-panel .facts").innerText()).includes(
        sprintName,
      ),
      `${tag}: planned ${keys[0]} in ${sprintName}`,
    );
    await page.keyboard.press("Escape");
    await page.waitForSelector("dialog[open]", { state: "detached" });

    await page.locator(".ptabs a", { hasText: T.sprints }).click();
    await quiet(page);
    await page
      .locator(".sprint-card", { hasText: sprintName })
      .getByRole("button", { name: T.startSprintButton, exact: true })
      .click();
    await page
      .locator("dialog[open]")
      .getByRole("button", { name: T.startSprint, exact: true })
      .click();
    await page.waitForSelector("dialog[open]", { state: "detached" });
    await quiet(page);

    await page.locator(".ptabs a", { hasText: T.board }).click();
    await quiet(page);
    await dragCard(page, device, keys[0], T.doing);
    check(
      same(await keysOf(page, T.doing), [keys[0]]),
      `${tag}: ${keys[0]} is in «${T.doing}»`,
    );
    await noSideways(page, `${tag} moved board`);
    await shot(page, "04-card-in-progress");
    await page.reload();
    await page.waitForSelector(".card");
    await quiet(page);
    check(
      same(await keysOf(page, T.doing), [keys[0]]),
      `${tag}: card remains in «${T.doing}» after reload`,
    );

    await directRoute(
      page,
      `${BASE}/organization`,
      "/projects",
      `${tag} /organization`,
    );
    await directRoute(page, `${BASE}/account`, "/projects", `${tag} /account`);
    await directRoute(
      page,
      `${BASE}/register`,
      "/projects",
      `${tag} /register`,
    );
    await directRoute(
      page,
      `${projectUrl}/members`,
      new URL(projectUrl).pathname,
      `${tag} project members route`,
    );
    await page.goto(`${BASE}/projects`);
    await quiet(page);
    check(
      (await page
        .getByRole("button", { name: T.joinWithCode, exact: true })
        .count()) === 0,
      `${tag}: project join dialog has no server-only entry point`,
    );
    await noServerControls(page, T, tag);
    check(
      (await page.locator("#username").count()) === 0,
      `${tag}: server-only routes never show sign-in`,
    );
    await noSideways(page, `${tag} server-only routes`);
    await shot(page, "05-server-only-routes");

    const stopped = await stopServer(server);
    server = null;
    check(stopped.graceful, `${tag}: SIGTERM shuts the process down in order (${stopped.how})`);
    server = startServer(dataDir);
    await server.ready;
    await page.reload();
    await quiet(page);
    check(
      (await page.getByText(T.workspaceTitle, { exact: true }).count()) === 0,
      `${tag}: restart does not show first launch again`,
    );
    check(
      (await page
        .locator('input[type="email"], input[type="password"]')
        .count()) === 0,
      `${tag}: restart does not ask for email or password`,
    );
    await page.goto(`${BASE}/plugins`);
    await page.locator(".plugin input").first().waitFor();
    check(
      same(
        await page
          .locator(".plugin input:checked")
          .evaluateAll((all) => all.map((box) => box.name)),
        ["ai"],
      ),
      `${tag}: the plugins answered at the beginning remain after the restart`,
    );
    await noSideways(page, `${tag} plugins page`);
    await shot(page, "06-plugins");
    await page.goto(`${BASE}/projects`);
    await quiet(page);
    check(
      (await page
        .getByRole("link", { name: `${T.open} ${projectName}`, exact: true })
        .count()) === 1,
      `${tag}: project remains after process restart`,
    );
    await page
      .getByRole("link", { name: `${T.open} ${projectName}`, exact: true })
      .click();
    await page.waitForSelector(".card");
    await quiet(page);
    check(
      same(await keysOf(page, T.doing), [keys[0]]),
      `${tag}: moved card remains in «${T.doing}» after process restart`,
    );
    await page.locator(".ptabs a", { hasText: T.backlog }).click();
    await page.waitForSelector(".backlog-section");
    await quiet(page);
    const rows = await page.locator(".backlog-row .key").allInnerTexts();
    check(
      keys.every((issueKey) => rows.includes(issueKey)),
      `${tag}: both issues remain after process restart (${rows})`,
    );
    await noSideways(page, `${tag} after process restart`);
    await shot(page, "06-persisted-after-restart");

    try {
      executeSqlite(
        dataDir,
        "CREATE TRIGGER smoke_forced_failure BEFORE INSERT ON comment BEGIN SELECT RAISE(ABORT, 'forced by the smoke test'); END;",
      );
      // The unplanned To-do issue stays in the backlog rather than the active board.
      await page.waitForSelector(".backlog-row");
      await backlogOpen(page, keys[1]).click();
      await page.waitForSelector("dialog[open] #new-comment");
      await page
        .locator("dialog[open] #new-comment")
        .fill("Smoke test comment");
      const commentResponsePromise = page.waitForResponse(
        (response) => isCommentPost(response.request()),
        { timeout: 15000 },
      );
      // Exempt only this request's expected server failure, not other write errors.
      expectedFailure.active = true;
      let commentResponse;
      try {
        await page
          .locator("dialog[open] .comment-form button[type=submit]")
          .click();
        commentResponse = await commentResponsePromise;
      } finally {
        expectedFailure.active = false;
      }
      await until(
        page,
        () => !!document.querySelector('dialog[open] .failure-code code'),
        undefined,
        { timeout: 15000, what: "the comment failure code" },
      );
      const screenId = await page
        .locator("dialog[open] .failure-code code")
        .innerText();
      const responseId = commentResponse.headers()["x-request-id"];
      const notice = page.locator('dialog[open] .notice[role="alert"]');
      const noticeText = await notice.innerText();
      check(
        commentResponse.status() === 500,
        `${tag}: comment POST answered 500 (${commentResponse.status()})`,
      );
      check(
        /^[0-9a-f]{32}$/.test(screenId) && screenId === responseId,
        `${tag}: failure code is a valid request id matching the response header (${screenId}, ${responseId})`,
      );
      check(
        noticeText.includes(T.code),
        `${tag}: failure notice shows the localized code label «${T.code}»`,
      );
      check(
        (await notice.locator(".failure-code button").count()) > 0,
        `${tag}: failure notice has a copy-code button`,
      );
      let errorLine;
      const logDeadline = Date.now() + 5000;
      while (!errorLine && Date.now() <= logDeadline) {
        errorLine = server
          .stderr()
          .split("\n")
          .find(
            (line) =>
              line.includes("ERROR") &&
              line.includes(`trace_id=${screenId}`) &&
              line.includes("internal_error") &&
              line.includes("forced by the smoke test"),
          );
        if (!errorLine) await page.waitForTimeout(100);
      }
      check(
        Boolean(errorLine),
        `${tag}: the logs write the failure with trace_id=${screenId} and its internal detail`,
      );
      const projectId = new URL(projectUrl).pathname.split("/").at(-1);
      check(
        Boolean(errorLine) &&
          errorLine.includes("http.route=") &&
          errorLine.includes("{issue}") &&
          !errorLine.includes(projectId),
        `${tag}: the failed request is logged with its route template, not its path`,
      );
      check(
        !/forced by the smoke test|SQLITE|sqlx|trigger/i.test(noticeText),
        `${tag}: failure notice does not show internal details`,
      );
      await shot(page, "07-forced-failure");
    } finally {
      executeSqlite(dataDir, "DROP TRIGGER IF EXISTS smoke_forced_failure;");
    }
    await page.keyboard.press("Escape");
    await page.waitForSelector("dialog[open]", { state: "detached" });
    await quiet(page);

    await checkApiResponses();
    check(
      await page.evaluate(() => !window.__horizontalScroll),
      `${tag}: no horizontal overflow during the whole pass`,
    );
    check(
      errors.length === 0,
      `${tag}: no page errors or CSP rejections${errors.length ? ` (${errors.join("; ")})` : ""}`,
    );
    check(
      refused.length === 0,
      `${tag}: no API write returned 4xx or 5xx${refused.length ? ` (${refused.join("; ")})` : ""}`,
    );
  } finally {
    // Each step on its own, so that the directory is always removed.
    await stopServer(server);
    await context?.close().catch((error) => console.error(`could not close the browser context: ${error.message}`));
    if (dataDir) {
      await fs
        .rm(dataDir, { recursive: true, force: true })
        .catch((error) => console.error(`could not remove ${dataDir}: ${error.message}`));
      directories.delete(dataDir);
    }
  }
}

async function main() {
  await fs.mkdir(OUT, { recursive: true });
  const browser = await chromium.launch();
  try {
    for (const pass of PASSES) {
      try {
        await walk(browser, pass);
      } catch (error) {
        check(
          false,
          `${pass.lang}-${pass.device}: smoke pass completed (${error.stack || error.message})`,
        );
      }
    }
  } finally {
    await browser.close();
  }
  if (failures.length) {
    console.error(`local mode smoke failed: ${failures.length} failure(s)`);
    process.exitCode = 1;
  } else {
    console.log("local mode smoke passed");
  }
}

main().catch((error) => {
  console.error(error.stack || error.message);
  process.exitCode = 1;
});
