<script setup lang="ts">
import { ref } from 'vue';

const count = ref(0);

function bump() {
  count.value += 1;
}
</script>
