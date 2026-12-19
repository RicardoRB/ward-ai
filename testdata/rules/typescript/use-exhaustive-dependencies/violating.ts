import { useCallback, useEffect, useMemo, useState } from 'react';

export function Counter(props) {
  const [count, setCount] = useState(0);
  const label = props.id;

  useEffect(() => {
    document.title = label + count;
  }, [label]);

  const add = useCallback(() => setCount(count + 1), [count, setCount]);
  const quiet = useMemo(() => 1, [label]);
  const loose = useEffect(() => {
    run(count);
  }, label);

  return [add, quiet, loose];
}
