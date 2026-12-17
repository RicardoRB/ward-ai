import { nextTick } from "vue";

nextTick(() => {
  refresh();
});
this.$nextTick(() => refresh());
