import { computed, effect, signal, untracked } from "@angular/core";

const first = signal("a");
const upper = computed(() => first().toUpperCase());
effect(() => {
  console.log(first());
});
const viaService = computed(() => this.service.value);
const viaHelper = computed(() => helper());
effect(() => {
  untracked(() => 1);
});
const viaMethod = computed(() => this.items.length);
