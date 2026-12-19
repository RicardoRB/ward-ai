// const first = function () {}; in a comment
const text = "const first = function () {};";
function declared() {
  return 1;
}
const arrow = () => 2;
const asyncArrow = async () => await arrow();
const value = compute(function () {
  return 4;
});
