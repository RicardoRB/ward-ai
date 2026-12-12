import { defineComponent } from "vue";

export default defineComponent({
  watch: {
    count: () => {
      refresh();
    },
    name: {
      handler: () => refresh(),
    },
  },
});
