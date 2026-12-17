import * as xpath from 'xpath';

export function select(req: any, doc: any) {
  return xpath.select("//user[@name='" + req.query.name + "']", doc);
}

export function evaluateInBrowser(req: any) {
  const id = req.params.id;
  return document.evaluate(`//*[@id="${id}"]`, document);
}
