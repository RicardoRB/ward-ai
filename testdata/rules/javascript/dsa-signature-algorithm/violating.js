import crypto from "node:crypto";

crypto.generateKeyPairSync("dsa", { modulusLength: 2048 });
crypto.createSign("DSA-SHA256");
