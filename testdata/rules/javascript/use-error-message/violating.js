function fail() {
  throw new Error();
}
const second = new TypeError();
const third = new RangeError("");
const fourth = Error();
