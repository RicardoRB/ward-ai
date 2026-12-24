import { createServer } from "node:http"

function safe(value: string) {
  return value.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;")
}
function card(input: { detail?: string }) {
  const detail = input.detail
  return `<pre>${detail ? safe(detail) : ""}</pre>`
}
export function failure(detail: string) {
  return `<main>${card({ detail })}</main>`
}
createServer((request, response) => {
  const url = new URL(request.url ?? "/", "http://localhost")
  const problem = url.searchParams.get("error")
  if (problem) response.writeHead(400, { "Content-Type": "text/html" }).end(failure(problem))
}).listen(0)
