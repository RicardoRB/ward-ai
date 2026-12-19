<template>
  <p>{{ name }}</p>
</template>

<script lang="ts">
export default {
  props: ['name'],
  data() {
    return { name: 'a', count: 1 };
  },
  computed: {
    count() {
      return 2;
    },
  },
  methods: {
    name() {},
  },
};
</script>
