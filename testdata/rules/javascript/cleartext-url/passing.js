export const settings = {
  baseUrl: 'https://api.payments.example.org/v1',
  endpoint: 'wss://stream.payments.example.org',
  url: 'http://localhost:3000',
  redirectUri: 'http://127.0.0.1:8080/callback',
  callbackUrl: 'http://billing.internal/hook',
  homepage: 'http://api.payments.example.org',
};

// baseUrl: 'http://api.payments.example.org/v1',
const quoted1032 = "baseUrl: 'http://api.payments.example.org/v1',";
const templated1032 = `baseUrl: 'http://api.payments.example.org/v1',`; // ward #1032

export const reserved = {
  url: 'http://example.com/?page=1',
  endpoint: 'http://www.example.org/a',
};
