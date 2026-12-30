export function handle(req, element) {
  const html = req.query.html;
  element.innerHTML = html;
}

export function json(req, res) {
  res.send(JSON.stringify(req.query.x));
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

// An escape that misses a character, a step of it or a path leaves the value unsafe.
function missingQuote(value) {
  return value.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
}
export function partialHelper(req, res) {
  res.send(missingQuote(req.query.a));
}
export function firstOccurrenceOnly(req, res) {
  res.send(req.query.a.replaceAll("&", "&amp;").replace("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;"));
}
export function regexWithoutGlobal(req, res) {
  res.send(req.query.a.replace(/&/g, "&amp;").replace(/</, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;"));
}
export function notAnEntity(req, res) {
  res.send(req.query.a.replaceAll("&", "&amp;").replaceAll("<", "<").replaceAll(">", "&gt;").replaceAll('"', "&quot;"));
}
export function decodedAfterwards(req, res) {
  res.send(req.query.a.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;").replaceAll("&lt;", "<"));
}
export function changedByAMethod(req, res) {
  res.send(req.query.a.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;").split("&lt;").join("<"));
}
export function rawAppended(req, res) {
  res.send(req.query.a.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;") + req.query.a);
}

function escapeText(value) {
  return value.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");
}
function escapedUnlessRaw(value, raw) {
  return raw ? value : escapeText(value);
}
export function onOnePathOnly(req, res) {
  res.send(escapedUnlessRaw(req.query.a, req.query.raw));
}
export function rawNextToEscaped(req, res) {
  const name = req.query.a;
  const safe = escapeText(name);
  res.send(`<p title="${safe}">${name}</p>`);
}
export function otherVariableWritten(req, res) {
  const name = req.query.a;
  const safe = escapeText(name);
  res.send(name);
}

const SHORT = { "&": "&amp;", "<": "&lt;", ">": "&gt;" };
export function tableLacksACharacter(req, res) {
  res.send(req.query.a.replace(/[&<>"]/g, (c) => SHORT[c] ?? c));
}
let loose = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" };
export function mutableTable(req, res) {
  res.send(req.query.a.replace(/[&<>"]/g, (c) => loose[c]));
}
const PATCHED = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" };
PATCHED["<"] = "<";
export function writtenTable(req, res) {
  res.send(req.query.a.replace(/[&<>"]/g, (c) => PATCHED[c]));
}
const PASSED = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" };
Object.assign(PASSED, overrides);
export function handedOverTable(req, res) {
  res.send(req.query.a.replace(/[&<>"]/g, (c) => PASSED[c]));
}
export function unprovenCallback(req, res) {
  res.send(req.query.a.replace(/[&<>"]/g, (c) => encodeChar(c)));
}

// Escaping for markup does not make a value safe to run as code.
export function escapedThenEvaluated(req) {
  eval(escapeText(req.query.a));
}
export function escapedThenCompiled(req) {
  return new Function(escapeText(req.query.a));
}
export function escapedInlineThenEvaluated(req) {
  eval(req.query.a.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;"));
}
function run(code) {
  eval(code);
}
export function escapedThenRunByAHelper(req) {
  run(escapeText(req.query.a));
}

// A step that can match more than whitespace, or computes its text, voids the escape.
export function decodesWithTheNewline(req, res) {
  res.send(req.query.a.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;").replace(/\n|&lt;/g, "<"));
}
export function classWithAnotherCharacter(req, res) {
  res.send(req.query.a.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;").replace(/[\n;]/g, ""));
}
export function computedReplacement(req, res) {
  res.send(req.query.a.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;").replace(/\n/g, () => req.query.a));
}
export function replacementWithADollar(req, res) {
  res.send(req.query.a.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;").replace(/\n/g, "$&"));
}
export function templateReplacement(req, res) {
  res.send(req.query.a.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;").replace(/\n/g, `${req.query.a}`));
}
export function onlyBreaksLines(req, res) {
  res.send(req.query.a.replace(/\n/g, "<br>").trim());
}

// Two tables beside each other: a use of one says nothing about the other.
const HANDED_OVER = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" };
const KEPT = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" };
KEPT[Object.keys(HANDED_OVER)[0]];
export function besideAKeptTable(req, res) {
  res.send(req.query.a.replace(/[&<>"]/g, (c) => HANDED_OVER[c]));
}
