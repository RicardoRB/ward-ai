<script setup lang="ts">
import { ref } from 'vue';
const count = ref(0);
const emit = defineEmits(['change']);
const props = defineProps(['id']);
</script>
