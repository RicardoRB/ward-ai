<script setup lang="ts">
const props = defineProps({ id: Number });
const other = withDefaults(defineProps(['a']), {});
</script>
