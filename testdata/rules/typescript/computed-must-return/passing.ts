import { computed, signal } from "@angular/core";

const count = signal(1);
const double = computed(() => {
  return count() * 2;
});
const triple = computed(() => count() * 3);
// computed(() => { count(); });
const text = "computed(() => { count(); })";
