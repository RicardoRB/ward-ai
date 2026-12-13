export function handle(req, element) {
  const html = req.query.html;
  element.textContent = html;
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

// An untrusted selector only picks an existing element: the markup written is the page's own.
const cardTitle = document.querySelector('.card-title');

function showCard(card) {
  cardTitle.innerHTML = card.dataset.label;
}

export function pickByQuery() {
  const wanted = new URLSearchParams(window.location.search).get('card') || 'first';
  const card = document.querySelector(`.card[data-id=${wanted}]`);
  if (card) showCard(card);
}

export function pickById(req) {
  const card = document.getElementById(req.query.id);
  cardTitle.innerHTML = card.dataset.label;
}

export function pickAll(req) {
  const cards = document.querySelectorAll(req.query.selector);
  cardTitle.innerHTML = cards[0].dataset.label;
}

export function pickClosest(req, node) {
  const card = node.closest(req.query.selector);
  cardTitle.innerHTML = card.dataset.label;
}

// An object or array literal is serialised as JSON by the response, not written as markup.
export function structuredObject(req, res) {
  res.status(200).send({user: JSON.stringify(req.query.user, null, 2), note: 'exported'});
}

export function structuredArray(req, res) {
  res.send([req.query.first, req.query.second]);
}

// A whole request object (not one member of it) and an array built by map are JSON too.
export function wholeObjects(req, res) {
  res.send(req.params);
  res.send(req.query);
}

export function mapped(req, res) {
  res.send(Object.keys(req.params).map((key) => [key, req.params[key]]));
}

// An untrusted position only picks which part of the page's own list is written.
export function slicePositions(req, res, names) {
  res.send('users ' + names.slice(req.params.from, req.params.to).join(', '));
}

// A param callback that converts the id with Number leaves handlers a number.
export function numberedParam(app) {
  app.param('id', (req, res, next, id) => {
    req.params.id = Number(id);
    next();
  });
  app.get('/post/:id', (req, res) => {
    res.send('post ' + req.params.id);
  });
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
