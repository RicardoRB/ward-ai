fn clients() {
    let text = "tls::Version::TLS_1_0 Protocol::Tlsv10 SslVersion::SSL3";
    // Protocol::Tlsv11
    let first = reqwest::Client::builder().min_tls_version(tls::Version::TLS_1_2);
    let second = TlsConnector::builder().min_protocol_version(Some(Protocol::Tlsv12));
    let third = builder.set_min_proto_version(Some(SslVersion::TLS1_3));
    let _ = (text, first, second, third);
}

fn refused(version: Protocol, other: SslVersion) -> bool {
    match version {
        Protocol::Sslv3 => true,
        Protocol::Tlsv10 | Protocol::Tlsv11 => true,
        _ => other == SslVersion::TLS1 || SslVersion::TLS1_1 != other,
    }
}
