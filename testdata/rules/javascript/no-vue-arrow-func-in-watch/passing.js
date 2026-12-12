import { defineComponent } from "vue";

export default defineComponent({
  watch: {
    count() {
      refresh();
    },
    name: {
      handler() {
        refresh();
      },
    },
  },
  methods: {
    pick: () => 1,
  },
});
// watch: { count: () => 1 }
const text = "watch: { count: () => 1 }";
