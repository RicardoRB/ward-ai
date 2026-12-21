import React, { useEffect, useLayoutEffect } from 'react';

export function Feed() {
  useEffect(async () => {
    await load();
  }, []);
  useLayoutEffect(async function () {
    await measure();
  }, []);
  React.useEffect(async () => {
    await load();
  }, []);
  return <div />;
}
