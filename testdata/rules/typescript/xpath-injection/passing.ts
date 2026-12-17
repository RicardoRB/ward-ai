import * as xpath from 'xpath';

export function fixed(req: any, doc: any) {
  return xpath.select('//user', doc);
}

export function numeric(req: any, doc: any) {
  const position = Number(req.query.position);
  return xpath.select1(`//user[${position}]`, doc);
}

// xpath.select("//user[@name='" + req.query.name + "']", doc);
const quoted1032 = "xpath.select(\"//user[@name='\" + req.query.name + \"']\", doc);";
const templated1032 = `xpath.select("//user[@name='" + req.query.name + "']", doc);`; // ward #1032
