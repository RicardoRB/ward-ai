function two(a, b) {
  if (a) { g(); }
  if (b) { g(); }
}

function chain(a, b) {
  if (a) { g(); } else if (b) { g(); } else { h(); }
}

const wildcard = (a) => {
  switch (a) {
    case 1: g(); break;
    default: h();
  }
};

const short = (a) => a ? 1 : 2;

function outer(a) {
  const inner = (b, c) => {
    if (b) { g(); }
    if (c) { g(); }
  };
  return inner;
}
