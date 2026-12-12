import express from 'express';

export const options = {
  csrf: false,
  cookie: true,
};

export const nested = {
  csrfProtection: { enabled: false },
};
