export function fixed(req) {
  req.session.role = 'guest';
  req.session.visits = 1;
}

export function converted(req) {
  req.session.page = Number(req.query.page);
  req.session.id = parseInt(req.query.id, 10);
}

export function readOnly(req) {
  return req.session.role;
}

export function otherObject(req) {
  const view = {};
  view.role = req.body.role;
  view[req.query.field] = 'x';
  return view;
}

export function fixedSetter(request) {
  request.session.set('role', 'guest');
}

export function storedLater(req, store) {
  store.role = req.body.role;
}
