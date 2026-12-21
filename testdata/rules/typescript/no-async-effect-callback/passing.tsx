import React, { useCallback, useEffect } from 'react';
import { useEffect as useOtherEffect } from './other-effects';

export function Feed() {
  useEffect(() => {
    const run = async () => {
      await load();
    };
    run();
  }, []);
  useEffect(() => {
    (async function () {
      await measure();
    })();
  }, []);
  const refresh = useCallback(async () => {
    await load();
  }, []);
  useOtherEffect(async () => {
    await load();
  }, []);
  React.useLayoutEffect(() => {
    void refresh();
  }, [refresh]);
  // useEffect(async () => { await load(); }, []);
  const text = 'useEffect(async () => {})';
  return <div onClick={async () => { await load(); }}>{text}</div>;
}
