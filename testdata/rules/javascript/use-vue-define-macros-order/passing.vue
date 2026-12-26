<script setup>
import { ref } from 'vue';
debugger;
const model = defineModel();
const props = defineProps(['id']);
const emit = defineEmits(['change']);
const count = ref(0);
</script>
