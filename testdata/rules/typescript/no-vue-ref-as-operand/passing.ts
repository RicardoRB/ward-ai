import { ref, reactive } from 'vue';
import { ref as otherRef } from './other';

const count = ref(0);
const same = ref(1);
const plain = otherRef(0);
const state = reactive({ total: 1 });

count.value++;
const next = count.value + 1;
const label = count.value ? 'some' : 'none';
if (count.value) {
  console.log(count);
}
const identical = count === same;
const other = plain + 1;
const total = state.total + 1;
function local(count) {
  return count + 1;
}
const call = String(count);
