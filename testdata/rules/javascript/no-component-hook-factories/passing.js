import React, { useState } from 'react';

function View({ label }) {
  return <p>{label}</p>;
}

export function makeView(label) {
  return () => View({ label });
}

export function useCounter() {
  return useState(0);
}

function format(value) {
  function pad(text) {
    return text + ' ';
  }
  return pad(String(value));
}

// function makeView() { function View() { return <p />; } }
const quoted1032 = "function makeView() { function View() { return <p />; } }";
const templated1032 = `function makeView() { function View() { return <p />; } }`; // ward #1032
