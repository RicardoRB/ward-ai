import { defineComponent } from 'vue';

export const first = defineComponent({ name: 'TodoItem', setup() {} });
export const second = defineComponent({ name: 'todo-item' });
export const third = defineComponent({ setup() {} });
const note = "defineComponent({ name: 'todo' })";
// defineComponent({ name: 'todo' })
const text = `defineComponent({ name: 'todo' })`; // ward #1032
