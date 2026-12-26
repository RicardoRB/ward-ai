import * as fs from 'fs';
import * as path from 'path';
import { readFileSync } from 'fs';
export function handle(req) {
  const name = req.query.name;
  return readFileSync('/data/report.txt');
}

export function sanitized(req, res) {
  res.sendFile(path.resolve('ftp/', path.basename(req.params.file)));
}

export function fixed(req, res) {
  res.download('report.pdf');
}

export function destructuredUnused({ params }: Request, res) {
  res.sendFile('index.html');
}

// A path that was resolved and then checked against a base is inside it.
export function contained(req, res) {
  const target = path.resolve('public', req.path);
  if (!target.startsWith(path.resolve('public') + path.sep) || target.endsWith('.env')) {
    return res.status(403).end();
  }
  return fs.readFileSync(target);
}

export function containedThrow(req) {
  const target = path.join('public', req.query.name);
  if (!target.startsWith('public/')) {
    throw new Error('outside the folder');
  }
  return fs.readFileSync(target);
}

export function containedInside(req) {
  const target = path.resolve('public', req.query.name);
  if (target.startsWith(`${path.resolve('public')}/`)) {
    return fs.readFileSync(target);
  }
  return undefined;
}

// Whatever key a lookup uses, a table of constants answers one of its own members.
const KINDS = { avatar: 'images/avatar.png', logo: 'images/logo.png' };
const FILES = new Map([['a', 'a.txt'], ['b', 'b.txt']]);

export function tableLookup(req) {
  const file = KINDS[req.query.kind];
  return fs.readFileSync(file);
}

export function mapLookup(req) {
  const file = FILES.get(req.params.id);
  return fs.readFileSync(file);
}

// A value that a list of constants accepted is one of those constants.
const KIND_LIST = ['avatar', 'logo'];

export function ternaryAllowList(req) {
  const url = req.body.imageUrl;
  const ext = ['jpg', 'png'].includes(url.split('.').slice(-1)[0]) ? url.split('.').slice(-1)[0] : 'jpg';
  fs.writeFileSync(`uploads/avatar.${ext}`, 'x');
}

export function insideAllowList(req) {
  const kind = req.query.kind;
  if (KIND_LIST.includes(kind)) {
    return fs.readFileSync('images/' + kind);
  }
  return undefined;
}

export function pastAllowList(req) {
  const kind = req.query.kind;
  if (!KIND_LIST.includes(kind)) {
    throw new Error('unknown kind');
  }
  return fs.readFileSync('images/' + kind);
}

// A function that throws unless its parameter is on the list vouches for its callers.
function requireKind(value) {
  if (!KIND_LIST.includes(value)) {
    throw new Error('unknown kind');
  }
}

export function validatedByCallee(req) {
  const kind = req.query.kind;
  requireKind(kind);
  return fs.readFileSync('images/' + kind);
}

export function defaultedConstant(req) {
  const file = req.query.file ? 'index.html' : 'about.html';
  return fs.readFileSync('public/' + file);
}

// A keyed read picks a member of the object or map: the key adds nothing to the value.
function loadIndex() {
  return { a: 'a.txt' };
}

export function keyedObjectRead(req) {
  const index = loadIndex();
  return fs.readFileSync('public/' + index[req.query.key]);
}

export function keyedMapRead(req) {
  const names = new Map();
  names.set('a', 'a.txt');
  return fs.readFileSync('public/' + names.get(req.query.key));
}

import fileType from 'file-type';
export async function detectedExtension(req) {
  const detected = await fileType.fromBuffer(req.body.data);
  return fs.readFileSync('uploads/1.' + detected.ext);
}

// A key that a lookup accepted into a collection that only this file writes to, with names of the
// program, and that the caller checked for null, is one of those names.
let knownNames: Map<string, string> | null = null;

async function loadKnown() {
  if (knownNames === null) {
    knownNames = new Map<string, string>();
    for (const name of ['a', 'b']) {
      knownNames.set(name, 'x');
    }
  }
  return knownNames;
}

const lookupKnown = async (key: string) => {
  const known = await loadKnown();
  if (known.has(key)) {
    return known.get(key) ?? null;
  }
  return null;
};

export async function readKnown(req, res) {
  const key = req.query.key;
  let found;
  try {
    found = await lookupKnown(key);
    if (found == null) {
      res.status(404).end();
      return;
    }
  } catch (error) {
    return;
  }
  return fs.readFileSync('public/' + key);
}

export async function readKnownFalsy(req, res) {
  const key = req.query.key;
  const found = await lookupKnown(key);
  if (!found) {
    return res.status(404).end();
  }
  return fs.readFileSync('public/' + key);
}

// A key that a cached listing of a directory proved to start the name of an entry holds no path
// separator: the function lists an entry only for a key that starts its name, and the caller left
// or took the other branch when the list was empty.
const listingCache: Record<string, { fixes: string[] }> = {};

export function listFixes(key: string) {
  if (listingCache[key]) {
    return listingCache[key];
  }
  const files = fs.readdirSync('data/fixes');
  const fixes: string[] = [];
  for (const file of files) {
    if (file.startsWith(`${key}_`)) {
      fixes.push(file);
    }
  }
  listingCache[key] = { fixes };
  return listingCache[key];
}

export function readListedExit(req, res) {
  const key = req.params.key;
  const data = listFixes(key);
  if (data.fixes.length === 0) {
    res.status(404).end();
    return;
  }
  return fs.readFileSync('public/' + key + '.yml');
}

export function readListedElse(req, res) {
  const key = req.body.key;
  const data = listFixes(key);
  if (data.fixes.length === 0) {
    res.status(404).end();
  } else {
    return fs.readFileSync('public/' + key + '.yml');
  }
}

// A value read out of a map that the program filled is one of its own values, whatever key asked.
const SERVED = new Map<string, string>();
for (const served of ['a', 'b']) {
  SERVED.set('/' + served, path.join('public', served + '.html'));
}

export function servedLookup(req, res) {
  const file = SERVED.get(req.url);
  if (!file) {
    return res.status(404).end();
  }
  return fs.readFileSync(file);
}

// A helper that resolves a name and throws unless the result is inside its folder vouches for its
// callers, also when it calls the path functions by name.
import { resolve, sep } from 'path';
const PUBLIC_ROOT = path.resolve('public');

function insidePublic(name: string) {
  const full = resolve(PUBLIC_ROOT, name);
  if (!full.startsWith(PUBLIC_ROOT + sep)) {
    throw new Error('outside the folder');
  }
  return full;
}

export function readInsidePublic(req) {
  return fs.readFileSync(insidePublic(req.query.name));
}
