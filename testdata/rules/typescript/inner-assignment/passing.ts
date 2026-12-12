let a = 0;
let b = 0;
a = 1;
b += 2;
a = b = 3;
for (a = 0; a < 3; a += 1) {}
while ((a = next())) {
  b = a;
}
do {
  b++;
} while ((b = more()));
const arrow = () => (a = 4);
const text = "call((a = 1))";
// const d = (a = 2);
const same = a === 1 && b == 2;
