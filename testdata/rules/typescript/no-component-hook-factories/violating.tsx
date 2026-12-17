import React, { useState } from 'react';

export function makeView(label) {
  function View() {
    return <p>{label}</p>;
  }
  return View;
}

export function makeCounter() {
  function useCounter() {
    return useState(0);
  }
  return useCounter;
}
