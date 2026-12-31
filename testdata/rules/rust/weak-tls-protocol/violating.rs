fn clients() {
    let first = reqwest::Client::builder().min_tls_version(tls::Version::TLS_1_0);
    let second = TlsConnector::builder().min_protocol_version(Some(Protocol::Tlsv11));
    let third = builder.set_min_proto_version(Some(SslVersion::SSL3));
    let fourth = Protocol::Sslv3;
}

fn enabled(name: &str, builder: &mut Builder) -> bool {
    match name {
        "old" => builder.set_min_proto_version(Some(SslVersion::TLS1)),
        _ => builder.set_min_proto_version(Some(SslVersion::TLS1_1)) == done,
    }
}

fn guarded(version: SslVersion, builder: &mut Builder) {
    if version == SslVersion::TLS1 {
        builder.set_min_proto_version(Some(SslVersion::TLS1));
    }
}

fn named(builder: &mut Builder) {
    const FLOOR: SslVersion = SslVersion::TLS1_1;
    builder.set_min_proto_version(Some(FLOOR));
}

fn chosen(name: &str) -> Version {
    match name {
        "old" => Version::TLS_1_0,
        _ => Version::TLS_1_1,
    }
}
