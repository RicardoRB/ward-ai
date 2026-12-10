import type {Shape} from './shape';
import {type Other, value} from './other';

opaque type Id = string;
type Props = {| +title: string, onClick?: () => void |};

export function h(x: number): number {
  return x;
}

const w = (h(1) as number);
const v = (h(2): number);

export component Card(title: string) renders Other {
  return <div title={title} />;
}
