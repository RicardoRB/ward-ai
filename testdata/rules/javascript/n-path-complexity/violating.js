function sequential(a, b, c) {
  if (a) { g(); }
  if (b) { g(); }
  if (c) { g(); }
}

class Box {
  operators(a, b, c, items) {
    if (a && b || c) { g(); }
    for (const item of items) { g(item); }
  }
}

const matched = (a, items) => {
  switch (a) {
    case 1: g(); break;
    case 2: g(); break;
    case 3: g(); break;
  }
  while (items) { g(); }
};

const handled = function (a) {
  try { g(); } catch (e) { h(); } finally { k(); }
  do { g(); } while (a);
  if (a) { g(); } else if (a) { g(); } else { h(); }
};
