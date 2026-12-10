function declared(first, second,) {
  return first + second;
}

const expression = function (left, right,) {
  return left - right;
};

const arrow = (alpha, beta,) => alpha * beta;
const single = (only,) => only;
const asyncArrow = async (x, y,) => x / y;

async function asynchronous(p, q,) {
  return p + q;
}

function* generator(m, n,) {
  yield m;
  yield n;
}

class Shape {
  constructor(width, height,) {
    this.width = width;
    this.height = height;
  }

  area(scale, offset,) {
    return this.width * this.height * scale + offset;
  }

  static make(w, h,) {
    return new Shape(w, h,);
  }
}

const holder = {
  method(one, two,) {
    return one + two;
  },
};

declared(1, 2,);
