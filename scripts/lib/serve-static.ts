// SPEC-0022 §3.8: serves one folder on 127.0.0.1 (loopback only) for
// scripts/updater-e2e.sh. Prints `PORT=<n>` once listening.
// Usage: bun scripts/lib/serve-static.ts <dir> [port]   (port 0 or none: any free one)
import { resolve, sep } from "node:path";

const [dir, portArg] = process.argv.slice(2);
if (!dir) {
  console.error("usage: bun scripts/lib/serve-static.ts <dir> [port]");
  process.exit(2);
}
const root = resolve(dir);

const server = Bun.serve({
  hostname: "127.0.0.1",
  port: Number(portArg ?? 0),
  async fetch(req) {
    if (req.method !== "GET" && req.method !== "HEAD") return new Response("method not allowed", { status: 405 });
    const path = decodeURIComponent(new URL(req.url).pathname);
    const file = resolve(root, `.${path === "/" ? "/index.html" : path}`);
    // Never outside the folder (no `..`, no absolute escapes).
    if (file !== root && !file.startsWith(root + sep)) return new Response("forbidden", { status: 403 });
    const body = Bun.file(file);
    if (!(await body.exists())) return new Response("not found", { status: 404 });
    console.error(`serve-static: ${req.method} ${path}`);
    return new Response(body);
  },
});

console.log(`PORT=${server.port}`);
