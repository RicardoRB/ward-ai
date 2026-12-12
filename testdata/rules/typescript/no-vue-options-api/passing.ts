import { defineComponent, ref } from 'vue';

export const counter = defineComponent({
  setup() {
    const count = ref(0);
    return { count };
  },
});
const note = "{ methods: { bump() {} } }";
// { methods: { bump() {} } }
const text = `{ computed: { double() { return 2; } } }`; // ward #1032
