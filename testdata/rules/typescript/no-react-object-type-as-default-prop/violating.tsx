import React from 'react';

export function List({ items = [], style = {}, label = 'none' }: any) {
  return <ul style={style}>{label}{items.length}</ul>;
}

export const Card = ({ tags = [] }: any) => <div>{tags.length}</div>;
