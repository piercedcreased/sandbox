// Runs JavaScript inside a copy of the game started with
// --remote-debugging-port. Used by the update test.
const [port, code] = process.argv.slice(2);
const pages = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
const ws = new WebSocket(pages.find((p) => p.type === "page").webSocketDebuggerUrl);
ws.onopen = () => ws.send(JSON.stringify({ id: 1, method: "Runtime.evaluate", params: { expression: code, returnByValue: true, awaitPromise: true, userGesture: true } }));
ws.onmessage = (m) => {
  const r = JSON.parse(m.data);
  if (r.id !== 1) return;
  console.log(r.result.exceptionDetails ? `ERROR ${r.result.exceptionDetails.exception?.description ?? "threw"}` : r.result.result.value);
  process.exit(0);
};
