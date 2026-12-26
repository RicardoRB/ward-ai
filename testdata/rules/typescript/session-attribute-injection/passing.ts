export function fixed(req: any) {
  req.session.role = 'guest';
  req.session.visits = 1;
}

export function converted(req: any) {
  req.session.page = Number(req.query.page);
  req.session.id = parseInt(req.query.id, 10);
}

export function readOnly(req: any) {
  return req.session.role;
}

export function otherObject(req: any) {
  const view = {};
  view.role = req.body.role;
  view[req.query.field] = 'x';
  return view;
}

export function fixedSetter(request: any) {
  request.session.set('role', 'guest');
}

export function storedLater(req: any, store: any) {
  store.role = req.body.role;
}
