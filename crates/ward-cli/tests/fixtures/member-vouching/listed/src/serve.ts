import fs from 'fs';

// The lookup proves that a key is one of the names only when no file writes another key.
let names: Map<string, string> | null = null;

export async function loadNames() {
  if (names === null) {
    names = new Map<string, string>();
    for (const name of ['home', 'about']) {
      names.set(name, 'page');
    }
  }
  return names;
}

const lookupName = async (key: string) => {
  const known = await loadNames();
  if (known.has(key)) {
    return known.get(key) ?? null;
  }
  return null;
};

export async function page(req, res) {
  const key = req.query.key;
  const found = await lookupName(key);
  if (!found) {
    return res.status(404).end();
  }
  return fs.readFileSync('pages/' + key);
}
