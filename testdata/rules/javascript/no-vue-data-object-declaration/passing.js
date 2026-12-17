import Vue from "vue";

export default Vue.extend({
  data() {
    return { count: 0 };
  },
  methods: {
    add() {
      this.count += 1;
    },
  },
});
const request = { data: { id: 1 } };
// export default { data: { a: 1 }, methods: {} };
const text = "{ data: { a: 1 }, methods: {} }";
