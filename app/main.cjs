const { app, BrowserWindow, ipcMain, Menu, shell } = require("electron");
const { autoUpdater } = require("electron-updater");
const fs = require("node:fs");
const path = require("node:path");

// Must match appId in electron-builder.json. Windows ties the taskbar pin to
// this id, so changing it would break every pin already out there.
app.setAppUserModelId("com.piercedcreased.sandbox");

const HOUR = 60 * 60 * 1000;
let win = null;
let status = { state: "checking" };
let restarting = false;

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
  win.webContents.on("before-input-event", (e, input) => {
    if (input.type === "keyDown" && input.key === "F11") win.setFullScreen(!win.isFullScreen());
    if (input.type === "keyDown" && input.key === "F12") win.webContents.toggleDevTools();
  });
  // Save the open scene before the window goes, so an update never loses it.
  let saved = false;
  win.on("close", (e) => {
    if (saved) return;
    e.preventDefault();
    saved = true;
    const done = () => {
      ipcMain.removeListener("saved", done);
      clearTimeout(limit);
      if (restarting) autoUpdater.quitAndInstall(true, true);
      else if (win) win.close();
    };
    const limit = setTimeout(done, 4000);
    ipcMain.once("saved", done);
    win.webContents.send("save");
  });
  win.on("closed", () => { win = null; });
  win.loadFile(path.join(__dirname, "..", "dist", "index.html"));
  watchForUpdates();
}

function report(next) {
  status = next;
  win?.webContents.send("update", status);
}

function watchForUpdates() {
  ipcMain.on("status", (e) => e.sender.send("update", status));
  ipcMain.on("restart", () => { restarting = true; win?.close(); });
  // A short log beside the saves, so a failed update can be explained.
  const file = path.join(app.getPath("userData"), "update.log");
  fs.writeFileSync(file, "");
  const log = (level) => (m) => fs.appendFile(file, `${new Date().toISOString()} ${level} ${m?.stack ?? m}\n`, () => {});
  autoUpdater.logger = { info: log("info"), warn: log("warn"), error: log("error"), debug: () => {} };
  if (!app.isPackaged) return report({ state: "current" });
  // Downloads quietly, then installs when the game closes.
  autoUpdater.autoDownload = true;
  autoUpdater.autoInstallOnAppQuit = true;
  autoUpdater.on("update-available", (i) => report({ state: "downloading", version: i.version }));
  autoUpdater.on("update-not-available", () => report({ state: "current" }));
  autoUpdater.on("update-downloaded", (i) => report({ state: "ready", version: i.version }));
  autoUpdater.on("error", () => { if (status.state !== "ready") report({ state: "offline" }); });
  // Try again soon after a failure: the PC may have only just come online.
  const check = async () => {
    let wait = HOUR;
    try {
      const found = await autoUpdater.checkForUpdates();
      await found?.downloadPromise;
    } catch { wait = 60 * 1000; }
    setTimeout(check, wait);
  };
  check();
}
