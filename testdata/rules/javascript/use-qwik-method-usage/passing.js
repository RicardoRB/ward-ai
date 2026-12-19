import { component$, useSignal, useTask$ } from '@builder.io/qwik';
import { useState } from './elsewhere';

export const Counter = component$(() => {
  const count = useSignal(0);
  useTask$(() => {
    useSignal(1);
  });
  return count;
});

export const useCounter = () => {
  const count = useSignal(0);
  return count;
};

export function useOther() {
  return useSignal(1);
}

export function plain() {
  return useState();
}
