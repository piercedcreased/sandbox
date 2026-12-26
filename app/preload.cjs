const { contextBridge, ipcRenderer } = require("electron");

contextBridge.exposeInMainWorld("shell", {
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
