<script lang="ts">
export default {
  props: ['count'],
  setup({ count }) {
    return () => count;
  },
};
</script>
