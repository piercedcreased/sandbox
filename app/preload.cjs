const { contextBridge, ipcRenderer } = require("electron");

contextBridge.exposeInMainWorld("shell", {
  /** Tells the app that this version of the game runs. */
  alive: () => ipcRenderer.send("alive"),
  onUpdate(f) {
    ipcRenderer.on("update", (_, status) => f(status));
    ipcRenderer.send("status");
  },
  onSave(f) {
    ipcRenderer.on("save", async () => {
      try { await f(); } finally { ipcRenderer.send("saved"); }
    });
  },
  check: () => ipcRenderer.send("check"),
  restart: () => ipcRenderer.send("restart"),
});
