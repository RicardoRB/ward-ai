import Vue from "vue";

export default Vue.extend({
  data: { count: 0 },
  methods: {
    add() {
      this.count += 1;
    },
  },
});
