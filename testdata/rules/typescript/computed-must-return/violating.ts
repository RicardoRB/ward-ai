import { computed, signal } from "@angular/core";

const count = signal(1);
const double = computed(() => {
  count();
});
