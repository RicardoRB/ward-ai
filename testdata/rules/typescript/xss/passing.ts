export function handle(req, element) {
  const html = req.query.html;
  element.textContent = html;
}

export function pick(request, response) {
  response.end(request.url === '/items?page=2' ? '[2]' : '[1]');
}

// A JSON document written after the same response was given a JSON content type is data.
export function typedHeader(request, response) {
  response.setHeader('Content-Type', 'application/json');
  response.end(JSON.stringify({headers: request.headers}));
}

export function typedHead(req, res) {
  res.writeHead(200, {'Content-Type': 'application/json; charset=utf-8'});
  res.write(JSON.stringify([req.url]));
  res.end(JSON.stringify(req.query.page));
}

export function typedType(req, res) {
  res.type('json');
  res.end(JSON.stringify(req.query.x));
}

export function typedBeforeBranch(req, res) {
  res.header('content-type', 'application/vnd.api+json');
  if (req.query.flag) {
    res.end(JSON.stringify(req.query.x));
  } else {
    res.write(JSON.stringify(req.query.y));
  }
}

// A plain-text response that browsers may not sniff cannot run a reflected value as markup.
function setFinalHeaders(res) {
  res.setHeader('Content-Type', 'text/plain; charset=utf-8');
  res.setHeader('X-Content-Type-Options', 'nosniff');
}

export function viaHelper(req, res) {
  setFinalHeaders(res);
  res.end(`Cannot ${req.method} ${req.url}`);
}

export function direct(req, res) {
  res.setHeader('Content-Type', 'text/plain');
  res.setHeader('X-Content-Type-Options', 'nosniff');
  res.send(req.query.name);
}

export function head(req, res) {
  res.writeHead(404, {'Content-Type': 'text/plain', 'X-Content-Type-Options': 'nosniff'});
  res.end(req.query.name);
}

export function shortType(req, res) {
  res.type('text');
  res.header('x-content-type-options', 'nosniff');
  res.send(req.query.name);
}

// An object or array literal is serialised as JSON by the response, not written as markup.
export function structuredObject(req, res) {
  res.status(200).send({user: JSON.stringify(req.query.user, null, 2), note: 'exported'});
}

export function structuredArray(req, res) {
  res.send([req.query.first, req.query.second]);
}

// A response typed text/plain is not run as markup, with or without nosniff.
export function plainOnly(req, res) {
  res.setHeader('Content-Type', 'text/plain');
  res.send(req.query.name);
}
export function helperWithoutNosniff(req, res) {
  setTextType(res);
  res.send(req.query.name);
}
function setTextType(res) {
  res.setHeader('Content-Type', 'text/plain');
}

// A request value that only picks which property of the error is printed is not part of the markup.
export function printedProperty(req, res, err) {
  res.send(String(req.headers['x-error-property'] ? err[req.headers['x-error-property']] : err.message));
}

// A response typed text/plain is not run as markup.
export function typedPlain(fastify) {
  fastify.post('/', (req, res) => {
    res.type('text/plain').send(req.body);
  });
}

export function typedPlainFirst(req, res) {
  res.type('text/plain');
  res.send(req.query.name);
}


// Text whose `&`, `<`, `>` and `"` are all replaced by their entities is safe in markup.
function escapeText(value: string) {
  return value.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");
}

export function helperEscaped(req, res) {
  res.send(`<pre>${escapeText(req.query.a)}</pre>`);
}

export function inlineEscaped(req, res) {
  res.send('<p>' + req.query.a.replace(/"/g, '&#34;').replace(/>/g, '&#x3E;').replace(/</g, '&#60;').replace(/&/g, '&#38;') + '</p>');
}

export function removedCharacters(req, res) {
  res.send(req.query.a.replace(/[<>]/g, "").replaceAll("&", "&amp;").replace(/\"/g, "&#x22;").replaceAll("'", "&#39;"));
}

const ENTITIES: Record<string, string> = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" };

export function byTable(req, res) {
  res.send(req.query.a.replace(/[&<>"']/g, (c) => ENTITIES[c as keyof typeof ENTITIES]));
}

export function byTableWithFallback(req, res) {
  res.send(req.query.a.replace(/[&<>"']/g, (c) => ENTITIES[c] ?? c));
  res.send(req.query.a.replace(/[&<>"]/g, c => ENTITIES[c] || c));
}

export function byFunctionAndInlineTable(req, res) {
  res.send(req.query.a.replaceAll(/[<>&"]/g, function (c) {
    return ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]!;
  }));
}

const escapeArrow = (value: string) => value.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");
function escapeTwice(value: string) {
  return escapeArrow(value);
}
function card(detail: string) {
  return `<pre>${detail ? escapeTwice(detail) : ""}</pre>`;
}

export function nestedHelpers(req, response) {
  response.writeHead(400, { "Content-Type": "text/html" }).end(card(req.query.error));
}

export function escapedInDocument(req, element) {
  element.innerHTML = (escapeText(req.query.a));
}

// Whitespace replaced by written text, and trimming, keep an escaped value escaped.
export function escapedThenBroken(req, res) {
  res.send(escapeText(req.query.a).replace(/\n/g, "<br>"));
  res.send(escapeText(req.query.a).replace(/\r?\n/g, "<br/>").replace(/(\r\n|\n|\r)/g, "<br>"));
  res.send(escapeText(req.query.a).replace(/\s+/g, " ").replaceAll("\n", "<br>").replace(/(?:[ \t]|\n)*/gm, ""));
  res.send(req.query.a.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;").replace(/\n/g, "<br>"));
}

export function trimmed(req, res) {
  res.send(req.query.a.trim().replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;").trim());
  res.send(req.query.a.replace(/\n/g, "<br>").trimStart().replaceAll("&", "&amp;").trimEnd().replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;"));
  res.send(escapeText(req.query.a).trim());
}

function escapeLines(value: string) {
  return escapeText(value).trim().replace(/\n/g, "<br>");
}
export function escapedLinesByAHelper(req, res) {
  res.send(escapeLines(req.query.a));
}

const FROZEN = Object.freeze({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" });
const FROZEN_CONSTANT = Object.freeze({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" } as const);
export function byFrozenTable(req, res) {
  res.send(req.query.a.replace(/[&<>"]/g, (c) => FROZEN[c]));
  res.send(req.query.a.replace(/[&<>"]/g, (c) => FROZEN_CONSTANT[c]));
}

// Two tables beside each other: a use of one says nothing about the other.
const HANDED_OVER = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" };
const KEPT = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" };
KEPT[Object.keys(HANDED_OVER)[0]];
export function besideAHandedOverTable(req, res) {
  res.send(req.query.a.replace(/[&<>"]/g, (c: string) => KEPT[c]));
}
