import crypto from "node:crypto";

crypto.generateKeyPairSync("ed25519");
crypto.createSign("SHA256");
// crypto.generateKeyPairSync("dsa");
const text = 'crypto.createSign("DSA-SHA256")';
