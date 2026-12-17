fn clients() {
    let text = "tls::Version::TLS_1_0 Protocol::Tlsv10 SslVersion::SSL3";
    // Protocol::Tlsv11
    let first = reqwest::Client::builder().min_tls_version(tls::Version::TLS_1_2);
    let second = TlsConnector::builder().min_protocol_version(Some(Protocol::Tlsv12));
    let third = builder.set_min_proto_version(Some(SslVersion::TLS1_3));
    let _ = (text, first, second, third);
}
