export const client = {
  apiKey: process.env.API_KEY,
  region: 'eu-west-1',
  accessToken: 'short',
  authToken: 'your-token-goes-here-please',
  clientSecret: 'a value with spaces in it',
};

// apiKey: 'aaaaaaaaaaaaaaaaaaaaaaaa',
const quoted1032 = "apiKey: 'aaaaaaaaaaaaaaaaaaaaaaaa',";
const templated1032 = `apiKey: 'aaaaaaaaaaaaaaaaaaaaaaaa',`; // ward #1032

// A field descriptor names a setting; the words of a camelCase identifier are no secret.
export const oauthFields = {
  clientSecret: "acmeOAuthClientSecret",
  apiKey: 'paymentGatewayApiKeyField',
};

// A value that spells itself as fake is a stand-in.
export const stubbed = {
  accessToken: 'fake-access-token-for-the-unit',
  authToken: "mock_token_value_0123456789",
  apiKey: 'stub-api-key-for-the-unit-test',
};
