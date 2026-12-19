<script lang="ts">
export default {
  props: ['hidden'],
  data() {
    return { visible: 1, 'with-dash': 2 };
  },
  computed: {
    _cache() {
      return this.visible;
    },
  },
  methods: {
    _load() {
      return { _x: 1, $y: 2 };
    },
  },
};
</script>
