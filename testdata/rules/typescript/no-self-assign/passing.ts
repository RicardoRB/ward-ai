function f(o) {
  o.total = o.total + 1;
}

class Session {
  count = 0;
  next(session: Session) {
    session.count = session.count! - 1;
  }
}
// o.total = o.total;
const quoted1032 = "o.total = o.total;";
const templated1032 = `o.total = o.total;`; // ward #1032
