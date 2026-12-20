describe("suite", () => {});

function declared() {
  function fit(width: number, max: number) {
    return Math.min(width, max);
  }
  return fit(1, 10);
}

function variable() {
  let fit = (width: number) => width;
  return fit(1);
}

function destructured() {
  const { fit } = { fit: (width: number) => width };
  return fit(1);
}

function parameter(fit: number) {
  return fit(1);
}

const arrow = (fit: number) => fit(1);

function fdescribe() {
  return 1;
}
fdescribe();
