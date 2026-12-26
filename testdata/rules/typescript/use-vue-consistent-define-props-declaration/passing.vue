<script setup lang="ts">
const props = withDefaults(defineProps<{ id: number }>(), { id: 1 });
const emit = defineEmits(['change']);
const model = defineModel();
</script>
