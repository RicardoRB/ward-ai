function declared(first: number, second: number,): number {
  return first + second;
}

const expression = function (left: number, right: number,) {
  return left - right;
};

const arrow = (alpha: number, beta: number,) => alpha * beta;
const single = (only: string,) => only;
const asyncArrow = async (x: number, y: number,) => x / y;

async function asynchronous(p: number, q: number,) {
  return p + q;
}

function* generator(m: number, n: number,) {
  yield m;
  yield n;
}

class Shape {
  constructor(private width: number, private height: number,) {}

  area(scale: number, offset: number,) {
    return this.width * this.height * scale + offset;
  }

  static make(w: number, h: number,) {
    return new Shape(w, h,);
  }
}

const holder = {
  method(one: number, two: number,) {
    return one + two;
  },
};

declared(1, 2,);
