export function handle(req, element) {
  const html = req.query.html;
  element.innerHTML = html;
}

export function json(req, res) {
  res.send(JSON.stringify(req.query.x));
}

// Plain text without nosniff can still be sniffed as HTML.
export function plainOnly(req, res) {
  res.setHeader('Content-Type', 'text/plain');
  res.send(req.query.name);
}

// nosniff does not help when the type is HTML, is not a literal, or is changed afterwards.
export function htmlNosniff(req, res) {
  res.setHeader('Content-Type', 'text/html');
  res.setHeader('X-Content-Type-Options', 'nosniff');
  res.send(req.query.name);
}

export function userType(req, res) {
  res.setHeader('Content-Type', req.query.type);
  res.setHeader('X-Content-Type-Options', 'nosniff');
  res.send(req.query.name);
}

export function retyped(req, res) {
  res.setHeader('Content-Type', 'text/plain');
  res.setHeader('X-Content-Type-Options', 'nosniff');
  res.setHeader('Content-Type', 'text/html');
  res.send(req.query.name);
}

export function unsniffed(req, res) {
  res.setHeader('Content-Type', 'text/plain');
  res.setHeader('X-Content-Type-Options', 'nosniff');
  res.removeHeader('X-Content-Type-Options');
  res.send(req.query.name);
}

export function conditional(req, res) {
  if (req.query.flag) {
    res.setHeader('Content-Type', 'text/plain');
    res.setHeader('X-Content-Type-Options', 'nosniff');
  }
  res.send(req.query.name);
}

export function writtenFirst(req, res) {
  res.send(req.query.name);
  res.setHeader('Content-Type', 'text/plain');
  res.setHeader('X-Content-Type-Options', 'nosniff');
}

export function anotherResponse(req, res, other) {
  other.setHeader('Content-Type', 'text/plain');
  other.setHeader('X-Content-Type-Options', 'nosniff');
  res.send(req.query.name);
}

// A helper counts only for the response it is given, and only when it sets both on every path.
function setTextType(res) {
  res.setHeader('Content-Type', 'text/plain');
}

function setFinalMaybe(res, flag) {
  if (flag) {
    res.setHeader('Content-Type', 'text/plain');
    res.setHeader('X-Content-Type-Options', 'nosniff');
  }
}

function setBoth(res) {
  res.setHeader('Content-Type', 'text/plain');
  res.setHeader('X-Content-Type-Options', 'nosniff');
}

export function helperWithoutNosniff(req, res) {
  setTextType(res);
  res.send(req.query.name);
}

export function helperOnCondition(req, res) {
  setFinalMaybe(res, req.query.flag);
  res.send(req.query.name);
}

export function helperForAnother(req, res, other) {
  setBoth(other);
  res.send(req.query.name);
}

// The untrusted value itself reaches the sink, even when the element is found by a selector.
export function writeIntoFound(req) {
  const target = document.querySelector('#out');
  target.innerHTML = req.query.html;
}

export function writeIntoSelected(req) {
  const target = document.querySelector(req.query.selector);
  target.innerHTML = req.query.html;
}

// One member of the request is a string the response writes as it is.
export function oneMember(req, res) {
  res.send(req.params.name);
}

// The text being cut is the untrusted value, so the cut part still is.
export function sliceText(req, res) {
  res.send(req.params.name.slice(0, 5));
}

// A param callback that only decodes the value does not make it safe, and other params stay raw.
export function decodedParam(app) {
  app.param('name', (req, res, next, name) => {
    req.params.name = decodeURIComponent(name);
    next();
  });
  app.get('/hi/:name', (req, res) => {
    res.send('hi ' + req.params.name);
  });
}

export function otherParam(app) {
  app.param('id', (req, res, next, id) => {
    req.params.id = Number(id);
    next();
  });
  app.get('/hi/:name', (req, res) => {
    res.send('hi ' + req.params.name);
  });
}

// The conversion in another function does not cover this handler.
export function elsewhere(app) {
  app.get('/post/:id', (req, res) => {
    res.send('post ' + req.params.id);
  });
}
