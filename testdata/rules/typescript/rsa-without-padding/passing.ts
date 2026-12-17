import crypto from "node:crypto";

crypto.publicEncrypt({ key, padding: crypto.constants.RSA_PKCS1_OAEP_PADDING }, data);
const RSA_NO_PADDING = 3;
// crypto.constants.RSA_NO_PADDING
const text = "crypto.constants.RSA_NO_PADDING";
