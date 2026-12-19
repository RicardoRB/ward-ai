import { routeAction$, routeLoader$ } from '@builder.io/qwik-city';

export const getProducts = routeLoader$(async () => []);
const useHidden = routeAction$(async () => ({}));
export const useOk = routeAction$(async () => ({}));
