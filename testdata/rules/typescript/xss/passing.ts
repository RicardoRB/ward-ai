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

