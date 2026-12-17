import React from 'react';

export function List({ items = [], style = {}, label = 'none' }) {
  return <ul style={style}>{label}{items.length}</ul>;
}

export const Card = ({ tags = [] }) => <div>{tags.length}</div>;
