import { defineComponent, defineProps } from 'vue';

export default defineComponent({
  props: ['label', 'title'],
});

export const other = {
  props: { item: { type: Object, key: 'id' }, label: String },
  key: 'unrelated',
};

defineProps(['name']);
defineProps({ label: String });

// props: ['key', 'label'],
const quoted1032 = "props: ['key', 'label'],";
const templated1032 = `props: ['key', 'label'],`; // ward #1032
