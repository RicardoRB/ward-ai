import { defineComponent } from 'vue';

export const counter = defineComponent({
  data() {
    return { count: 0 };
  },
});

export const other = defineComponent({
  methods: { bump() {} },
});

export const third = { computed: { double() { return 2; } } };
