<template>
  <button @click="save">{{ label }}</button>
</template>

<script setup lang="ts">
import { ref } from 'vue';

let label = 'save';
const count = ref(0);
function save() {
  count.value += 1;
}
</script>
