import tls from "node:tls";

tls.connect({ host: "a", secureProtocol: "TLSv1_2_method" });
tls.createSecureContext({ minVersion: "TLSv1.2" });
tls.createSecureContext({ maxVersion: "TLSv1.3" });
// tls.createSecureContext({ minVersion: "TLSv1" });
const text = '{ minVersion: "TLSv1" }';
