import React from 'react';

const NO_ITEMS = [];

export function List({ items = NO_ITEMS, label = 'none', count = 0 }) {
  return <ul>{label}{items.length}{count}</ul>;
}

function helper({ items = [] }) {
  return items.length;
}

// function List({ items = [] }) {
const quoted1032 = "function List({ items = [] }) {";
const templated1032 = `function List({ items = [] }) {`; // ward #1032
