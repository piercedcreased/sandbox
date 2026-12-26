// Compiles the engine and packs the whole interface into one HTML file.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import esbuild from "esbuild";

execFileSync("cargo", ["build", "--release", "--target", "wasm32-unknown-unknown", "--manifest-path", "engine/Cargo.toml"], { stdio: "inherit" });
const bundle = async (entry) => {
  const r = await esbuild.build({
    entryPoints: [entry], bundle: true, minify: true, write: false, format: "esm", target: "chrome130", charset: "utf8",
    loader: { ".wasm": "binary", ".ogg": "binary", ".woff2": "dataurl", ".woff": "empty" },
  });
  return r.outputFiles[0].text;
};
const [js, css] = await Promise.all([bundle("src/main.ts"), bundle("src/style.css")]);
const html = readFileSync("src/index.html", "utf8")
  .replace("/*CSS*/", () => css)
  .replace("/*JS*/", () => js.replaceAll("</script", "<\\/script"));
mkdirSync("dist", { recursive: true });
writeFileSync("dist/index.html", html);
// What installed copies read to find a new game. Kept out of the app package.
const { version, shell } = JSON.parse(readFileSync("package.json", "utf8"));
mkdirSync("release", { recursive: true });
writeFileSync("release/game.html", html);
writeFileSync("release/game.json", JSON.stringify({ version, shell, sha512: createHash("sha512").update(html).digest("base64") }));
console.log(`dist/index.html ${(html.length / 1024).toFixed(0)} KB`);
