describe("suite", () => {});

function declared() {
  function xit(width, max) {
    return Math.min(width, max);
  }
  return xit(1, 10);
}

function variable() {
  let xit = (width) => width;
  return xit(1);
}

function destructured() {
  const { xit } = { xit: (width) => width };
  return xit(1);
}

function parameter(xit) {
  return xit(1);
}

const arrow = (xit) => xit(1);

function xdescribe() {
  return 1;
}
xdescribe();
