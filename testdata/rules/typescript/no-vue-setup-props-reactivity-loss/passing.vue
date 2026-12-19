<script lang="ts">
export default {
  props: ['count'],
  setup(props, { emit }) {
    const { count } = toRefs(props);
    return () => props.count + count.value;
  },
  methods: {
    show({ id }) {
      return id;
    },
  },
};
</script>
