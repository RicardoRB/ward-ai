import { ref, computed as derived } from 'vue';

const count = ref(0);
const doubled = derived(() => count.value * 2);

count++;
const next = count + 1;
const label = count ? 'some' : 'none';
if (count) {
  console.log('counted');
}
const negated = !count;
count += 2;
const isZero = count === 0;
const both = doubled && 1;
