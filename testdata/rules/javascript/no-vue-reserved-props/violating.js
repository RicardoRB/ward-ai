import { defineComponent, defineProps } from 'vue';

export default defineComponent({
  props: ['key', 'label'],
});

export const other = {
  props: { ref: String, label: String },
};

defineProps(['is']);
defineProps({ ref_key: String });
