// Two kinds of update.
//
// Quick: the whole game is one HTML file, so most releases only replace that.
// It is fetched, checked and swapped in without touching the installed app.
//
// Full: when a release changes this shell (the "shell" number in package.json),
// the Windows installer runs instead.
const { app, net } = require("electron");
const crypto = require("node:crypto");
const fs = require("node:fs");
const path = require("node:path");

const HOUR = 60 * 60 * 1000;
const MINUTE = 60 * 1000;
const pkg = require("../package.json");
const builtIn = { version: pkg.version, file: path.join(__dirname, "..", "dist", "index.html") };
const folder = path.join(app.getPath("userData"), "game");
const record = path.join(folder, "current.json");

const newer = (a, b) => {
  const [x, y] = [a, b].map((v) => String(v).split(".").map(Number));
  for (let i = 0; i < 3; i++) if ((x[i] || 0) !== (y[i] || 0)) return (x[i] || 0) > (y[i] || 0);
  return false;
};
const digest = (data) => crypto.createHash("sha512").update(data).digest("base64");
const readRecord = () => { try { return JSON.parse(fs.readFileSync(record, "utf8")); } catch { return {}; } };
function writeRecord(r) {
  fs.mkdirSync(folder, { recursive: true });
  fs.writeFileSync(`${record}.tmp`, JSON.stringify(r));
  fs.renameSync(`${record}.tmp`, record);
}

/** The newest game on this computer that is whole and not known to be broken. */
function newest() {
  const r = readRecord();
  try {
    if (r.version && newer(r.version, builtIn.version) && Number(r.shell) === Number(pkg.shell)) {
      const file = path.join(folder, "game.html");
      if (digest(fs.readFileSync(file)) === r.sha512) return { version: r.version, file };
    }
  } catch { /* missing or damaged: use the one that came with the app */ }
  return builtIn;
}

/** Forget a downloaded game that didn't start, and don't fetch it again. */
function reject(version) {
  writeRecord({ bad: version });
}

function feed() {
  if (!app.isPackaged) return process.env.SANDBOX_FEED;
  const text = fs.readFileSync(path.join(process.resourcesPath, "app-update.yml"), "utf8");
  const get = (k) => text.match(new RegExp(`^${k}:\\s*(\\S+)`, "m"))?.[1];
  return get("provider") === "generic" ? get("url") : `https://github.com/${get("owner")}/${get("repo")}/releases/latest/download`;
}

function start(running, report) {
  const file = path.join(app.getPath("userData"), "update.log");
  try { fs.writeFileSync(file, ""); } catch { /* the log is only a help */ }
  const log = (m) => fs.appendFile(file, `${new Date().toISOString()} ${m?.stack ?? m}\n`, () => {});
  const base = feed();
  let next, busy = false, ready = null, installer = null;

  async function get(name) {
    const r = await net.fetch(`${base}/${name}`, { cache: "no-store" });
    if (!r.ok) throw new Error(`${name}: HTTP ${r.status}`);
    return Buffer.from(await r.arrayBuffer());
  }

  async function quick(info) {
    report({ state: "downloading", version: info.version });
    const game = await get("game.html");
    if (digest(game) !== info.sha512) throw new Error("The download doesn't match its checksum");
    fs.mkdirSync(folder, { recursive: true });
    const target = path.join(folder, "game.html");
    fs.writeFileSync(`${target}.tmp`, game);
    fs.renameSync(`${target}.tmp`, target);
    writeRecord({ version: info.version, shell: info.shell, sha512: info.sha512 });
    ready = { kind: "quick", version: info.version };
  }

  async function full(info) {
    if (!app.isPackaged) return;
    if (!installer) {
      installer = require("electron-updater").autoUpdater;
      installer.logger = { info: log, warn: log, error: log, debug() {} };
      installer.on("error", () => {});
    }
    report({ state: "downloading", version: info.version });
    const found = await installer.checkForUpdates();
    if (!found?.downloadPromise) throw new Error("The installer isn't available yet");
    await found.downloadPromise;
    ready = { kind: "full", version: info.version };
  }

  async function check() {
    if (busy) return;
    busy = true;
    clearTimeout(next);
    let wait = HOUR;
    if (!ready) report({ state: "checking" });
    try {
      const info = JSON.parse(String(await get("game.json")));
      log(`running ${running()}, latest ${info.version}, shell ${info.shell}`);
      if (newer(info.version, ready?.version ?? running()) && info.version !== readRecord().bad) {
        await (Number(info.shell) === Number(pkg.shell) ? quick(info) : full(info));
      }
      report(ready ? { state: "ready", version: ready.version } : { state: "current" });
    } catch (e) {
      log(e);
      wait = MINUTE;
      // An update that is already waiting still counts.
      report(ready ? { state: "ready", version: ready.version } : { state: "offline" });
    }
    busy = false;
    next = setTimeout(check, wait);
  }

  if (!base) { report({ state: "current" }); return { check() { report({ state: "current" }); }, ready: () => null, used() {}, install() {} }; }
  check();
  return {
    check,
    ready: () => ready,
    used() { ready = null; },
    // Not silent, so a small progress window shows that something is happening.
    install: () => installer.quitAndInstall(false, true),
  };
}

module.exports = { newest, reject, start, builtIn };
