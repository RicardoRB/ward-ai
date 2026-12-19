import { routeAction$ } from '@builder.io/qwik-city';

export const useSave = routeAction$(async () => ({}));
export const odd = routeLoader$(async () => []);
export const component = () => routeAction$;
