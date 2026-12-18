import xmlbuilder from 'xmlbuilder';

export function note(req: any) {
  const text = req.body.note;
  return xmlbuilder.create('doc').ele('note').raw(text).end();
}

export function direct(req: any) {
  return xmlbuilder.create('doc').raw(req.query.fragment).end();
}
