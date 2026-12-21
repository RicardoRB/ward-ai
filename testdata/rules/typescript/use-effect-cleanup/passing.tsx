import React, { useEffect, useLayoutEffect } from 'react';
import { useEffect as useOtherEffect } from './other-effects';

export function Panel({ el, store }: any) {
  useEffect(() => {
    window.addEventListener('resize', fit);
    return () => window.removeEventListener('resize', fit);
  }, []);
  useEffect(() => {
    const id = setInterval(tick, 1000);
    return () => {
      clearInterval(id);
    };
  }, []);
  useEffect(() => {
    const id = setTimeout(done, 500);
    function stop() {
      clearTimeout(id);
    }
    return stop;
  }, []);
  useEffect(() => {
    return store.subscribe(render);
  }, [store]);
  useEffect(() => store.subscribe(render), [store]);
  useEffect(() => {
    const observer = new ResizeObserver(fit);
    observer.observe(el);
    return () => observer.disconnect();
  }, [el]);
  useLayoutEffect(() => {
    const unsubscribe = store.subscribe(render);
    return unsubscribe;
  }, [store]);
  useEffect(() => {
    if (!el) return;
    const id = setTimeout(done, 5);
    return () => clearTimeout(id);
  }, [el]);
  useEffect(() => {
    const image = new Image();
    image.addEventListener('load', done);
    image.src = el;
  }, [el]);
  useEffect(() => {
    analytics.observe(el);
    const send = () => setTimeout(done, 1);
    el.onclick = send;
  }, [el]);
  useEffect(() => {
    load();
  }, []);
  useOtherEffect(() => {
    window.addEventListener('resize', fit);
  }, []);
  React.useEffect(() => {
    // window.addEventListener('resize', fit);
    log('window.addEventListener');
  }, []);
  return <div />;
}
