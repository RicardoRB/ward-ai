describe("suite", () => {});

function declared() {
  function xit(width: number, max: number) {
    return Math.min(width, max);
  }
  return xit(1, 10);
}

function variable() {
  let xit = (width: number) => width;
  return xit(1);
}

function destructured() {
  const { xit } = { xit: (width: number) => width };
  return xit(1);
}

function parameter(xit: number) {
  return xit(1);
}

const arrow = (xit: number) => xit(1);

function xdescribe() {
  return 1;
}
xdescribe();
