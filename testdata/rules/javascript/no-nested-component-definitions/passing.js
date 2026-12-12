import React from 'react';

function Row() {
  return <li>row</li>;
}

export function Page() {
  const Model = Object;
  const helper = () => 1;
  function renderRow() {
    return <li>{helper()}</li>;
  }
  return <ul><Row />{renderRow()}{String(Model)}</ul>;
}

// function Row() { return <li>row</li>; }
const quoted1032 = "function Row() { return <li>row</li>; }";
const templated1032 = `function Row() { return <li>row</li>; }`; // ward #1032
