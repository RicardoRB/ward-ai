<template>
  <p>{{ title }}</p>
</template>

<script lang="ts">
const name = 'name';
export default {
  props: ['title', 'subtitle'],
  data() {
    return { name: 'a', count: 1 };
  },
  computed: {
    total() {
      return this.count + 1;
    },
    ...mapState(['name']),
    [name]: () => 1,
  },
  methods: {
    save() {
      const count = 2;
      return { count, name: 'b' };
    },
  },
};
</script>
