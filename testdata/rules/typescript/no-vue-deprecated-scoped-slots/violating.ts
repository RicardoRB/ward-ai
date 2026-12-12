import { h } from "vue";

const view = {
  render() {
    return h("div", { scopedSlots: { item: () => 1 } }, this.$scopedSlots.default());
  },
};
