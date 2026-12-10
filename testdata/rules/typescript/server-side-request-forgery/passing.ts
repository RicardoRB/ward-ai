export function constant() {
  return fetch('https://api.example.com/status');
}

export function numeric(req: any) {
  const id = Number(req.query.id);
  return fetch('https://api.example.com/items/' + id);
}

// A method named fetch on a value of a declared type is not the network call: a stub routes the
// request by the object that its id names, not by the host of the URL.
type Stub = { fetch(request: Request): Promise<Response> };
type Namespace = { idFromName(name: string): string; get(id: string): Stub };

export function forward(request: Request, rooms: Namespace, room: string): Promise<Response> {
  const target = rooms.get(rooms.idFromName(room));
  const next = new URL(request.url);
  next.searchParams.set('room', room);
  return target.fetch(new Request(next.toString(), request));
}

export function forwardQuery(req: any, stub: Stub): Promise<Response> {
  return stub.fetch(new Request(req.query.url));
}
