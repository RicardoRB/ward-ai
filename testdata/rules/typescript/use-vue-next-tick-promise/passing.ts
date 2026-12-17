import { nextTick } from "vue";

await nextTick();
const pending = nextTick;
// nextTick(() => refresh());
const text = "nextTick(() => refresh())";
