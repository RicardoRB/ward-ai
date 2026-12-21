describe("suite", () => {});

function declared() {
  function fit(width, max) {
    return Math.min(width, max);
  }
  return fit(1, 10);
}

function variable() {
  let fit = (width) => width;
  return fit(1);
}

function destructured() {
  const { fit } = { fit: (width) => width };
  return fit(1);
}

function parameter(fit) {
  return fit(1);
}

const arrow = (fit) => fit(1);

function fdescribe() {
  return 1;
}
fdescribe();
