import express from 'express';

export const options = {
  csrf: true,
  csrfProtection: { enabled: true },
  csrfToken: false,
};

// csrf: false,
const quoted1032 = "csrf: false,";
const templated1032 = `csrf: false,`; // ward #1032
