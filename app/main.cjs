const { app, BrowserWindow, ipcMain, Menu, shell } = require("electron");
const path = require("node:path");

// Must match appId in electron-builder.json. Windows ties the taskbar pin to
// this id, so changing it would break every pin already out there.
app.setAppUserModelId("com.piercedcreased.sandbox");

const updates = require("./updater.cjs");
let win = null;
let game = null;
let updater = null;
let status = { state: "checking" };
/** Set once the window may really close. */
let leaving = false;
let saving = null;

if (!app.requestSingleInstanceLock()) app.quit();
else app.whenReady().then(open);

app.on("second-instance", () => {
  if (!win) return;
  if (win.isMinimized()) win.restore();
  win.focus();
});
app.on("window-all-closed", () => app.quit());

function open() {
  Menu.setApplicationMenu(null);
  win = new BrowserWindow({
    width: 1500, height: 900, minWidth: 760, minHeight: 520, show: false,
    backgroundColor: "#151413", title: "SANDBOX", icon: path.join(__dirname, "icon.png"),
    webPreferences: { preload: path.join(__dirname, "preload.cjs"), sandbox: true, contextIsolation: true },
  });
  win.once("ready-to-show", () => { win.maximize(); win.show(); });
  win.webContents.setWindowOpenHandler(({ url }) => {
    if (url.startsWith("https://")) shell.openExternal(url);
    return { action: "deny" };
  });
  win.webContents.on("will-navigate", (e) => e.preventDefault());
  // The side buttons of a mouse mean back and forward. After an update that
  // would leave the game for the previous version, or for a blank page.
  win.webContents.on("did-navigate", () => win?.webContents.navigationHistory.clear());
  win.webContents.on("before-input-event", (e, input) => {
    if (input.type === "keyDown" && input.key === "F11") win.setFullScreen(!win.isFullScreen());
    if (input.type === "keyDown" && input.key === "F12") win.webContents.toggleDevTools();
  });
  win.on("close", (e) => {
    if (leaving) return;
    e.preventDefault();
    saveScene().then(() => { leaving = true; win?.close(); });
  });
  win.on("closed", () => { win = null; });

  ipcMain.on("alive", () => alive());
  ipcMain.on("status", (e) => { alive(); e.sender.send("update", status); });
  ipcMain.on("check", () => updater?.check(true));
  ipcMain.on("restart", restart);
  load(updates.newest());
  updater = updates.start(() => game.version, (s) => { status = s; win?.webContents.send("update", s); });
}

let alive = () => {};
function load(next) {
  game = next;
  // A downloaded game that doesn't come up is dropped for the built-in one.
  let timer;
  const fail = () => { alive(); if (win) { updates.reject(next.version); load(updates.builtIn); } };
  alive = () => { clearTimeout(timer); win?.webContents.off("render-process-gone", fail); alive = () => {}; };
  if (next !== updates.builtIn) {
    timer = setTimeout(fail, 60000);
    win.webContents.once("render-process-gone", fail);
  }
  win.loadFile(next.file).catch(() => {});
}

/** Ask the game to store the open scene. Every caller shares one save. */
function saveScene() {
  saving ??= new Promise((done) => {
    const limit = setTimeout(finish, 4000);
    function finish() {
      clearTimeout(limit);
      ipcMain.removeListener("saved", finish);
      saving = null;
      done();
    }
    ipcMain.once("saved", finish);
    win.webContents.send("save");
  });
  return saving;
}

let restarting = false;
async function restart() {
  // A double-click must not start this twice, or closing would win the race
  // and the game would update without opening again.
  const ready = updater?.ready();
  if (restarting || !ready || !win) return;
  restarting = true;
  await saveScene();
  if (ready.kind === "quick") {
    updater.used();
    restarting = false;
    status = { state: "current" };
    if (win) load(updates.newest());
  } else {
    leaving = true;
    updater.install();
  }
}
