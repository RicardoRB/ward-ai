fn clients() {
    let first = reqwest::Client::builder().min_tls_version(tls::Version::TLS_1_0);
    let second = TlsConnector::builder().min_protocol_version(Some(Protocol::Tlsv11));
    let third = builder.set_min_proto_version(Some(SslVersion::SSL3));
    let fourth = Protocol::Sslv3;
}
