// Serves the finished pages as GitHub Pages does, to look at them and for the tests in a browser.
import { existsSync, readFileSync, statSync } from "node:fs"
import { createServer } from "node:http"
import { extname, join, normalize } from "node:path"
import { fileURLToPath } from "node:url"
import { gzipSync } from "node:zlib"

const site = fileURLToPath(new URL("../dist/client", import.meta.url))
const types: Partial<Record<string, string>> = {
  ".html": "text/html; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".md": "text/markdown; charset=utf-8",
  ".txt": "text/plain; charset=utf-8",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".woff2": "font/woff2",
  ".m4a": "audio/mp4",
}

createServer((request, response) => {
  const { pathname } = new URL(request.url ?? "/", "http://localhost")
  const path = join(site, normalize(decodeURIComponent(pathname)))
  const isFolder = existsSync(path) && statSync(path).isDirectory()
  if (isFolder && !pathname.endsWith("/")) {
    response.writeHead(301, { location: `${pathname}/` }).end()
    return
  }
  const wanted = isFolder ? join(path, "index.html") : path
  const found = existsSync(wanted)
  const file = found ? wanted : join(site, "404.html")
  const type = types[extname(file)] ?? "application/octet-stream"
  const headers = { "content-type": type, "cache-control": "max-age=600" }
  const body = readFileSync(file)
  if (/^(text|image\/svg)/.test(type)) {
    response
      .writeHead(found ? 200 : 404, { ...headers, "content-encoding": "gzip" })
      .end(gzipSync(body))
    return
  }
  // Safari plays only a sound that it can ask for in parts.
  const part = /^bytes=(\d+)-(\d*)$/.exec(request.headers.range ?? "")
  if (!part) {
    response.writeHead(200, { ...headers, "accept-ranges": "bytes" }).end(body)
    return
  }
  const from = Number(part[1])
  const to = Math.min(Number(part[2] || Infinity), body.length - 1)
  const range = `bytes ${from}-${to}/${body.length}`
  response
    .writeHead(206, { ...headers, "content-range": range })
    .end(body.subarray(from, to + 1))
}).listen(4186, () => console.log("http://localhost:4186"))
