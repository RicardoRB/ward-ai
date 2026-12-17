import tls from "node:tls";

tls.connect({ host: "a", secureProtocol: "TLSv1_method" });
tls.createSecureContext({ minVersion: "TLSv1" });
tls.createSecureContext({ maxVersion: "TLSv1.1" });
