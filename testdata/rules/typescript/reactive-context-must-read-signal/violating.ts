import { computed, effect, linkedSignal } from "@angular/core";

const constant = computed(() => 1 + 2);
effect(() => {
  console.log("static", Math.max(1, 2));
});
const first = signal("a");
const forgotten = computed(() => first);
const linked = linkedSignal(() => `${[1, 2].length}`);
