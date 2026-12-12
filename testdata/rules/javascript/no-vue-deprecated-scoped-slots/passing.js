import { h } from "vue";

const view = {
  render() {
    return h("div", { slots: { item: () => 1 } }, this.$slots.default());
  },
};
// this.$scopedSlots.default();
const text = "this.$scopedSlots.default()";
