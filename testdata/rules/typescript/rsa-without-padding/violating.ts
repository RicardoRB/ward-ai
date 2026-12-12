import crypto from "node:crypto";

crypto.publicEncrypt({ key, padding: crypto.constants.RSA_NO_PADDING }, data);
