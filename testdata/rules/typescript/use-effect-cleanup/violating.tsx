import React, { useEffect, useLayoutEffect } from 'react';

export function Panel({ el, store }: any) {
  useEffect(() => {
    window.addEventListener('resize', fit);
  }, []);
  useEffect(() => {
    const id = setInterval(tick, 1000);
    log(id);
  }, []);
  useEffect(() => {
    setTimeout(done, 500);
  }, []);
  useEffect(() => {
    store.subscribe(render);
  }, [store]);
  useEffect(() => {
    const observer = new ResizeObserver(fit);
    observer.observe(el);
  }, [el]);
  useEffect(() => {
    new IntersectionObserver(show).observe(el);
  }, [el]);
  useEffect(() => window.addEventListener('scroll', fit), []);
  useLayoutEffect(() => {
    window.setTimeout(done, 10);
  }, []);
  React.useEffect(function () {
    document.addEventListener('keydown', fit);
    return;
  }, []);
  useEffect(() => {
    if (el) {
      el.addEventListener('click', fit);
    }
  }, [el]);
  return <div />;
}
