import * as xpath from 'xpath';

export function select(req, doc) {
  return xpath.select("//user[@name='" + req.query.name + "']", doc);
}

export function evaluateInBrowser(req) {
  const id = req.params.id;
  return document.evaluate(`//*[@id="${id}"]`, document);
}
