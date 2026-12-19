<script lang="ts">
export default {
  data() {
    return { _hidden: 1, ok: 2, $el: 3 };
  },
  computed: {
    $data() {
      return this.ok;
    },
  },
};
</script>
