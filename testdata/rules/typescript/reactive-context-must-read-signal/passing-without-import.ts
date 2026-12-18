const constant = computed(() => 1 + 2);
effect(() => {
  console.log("static");
});
