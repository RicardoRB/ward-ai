func configure(configuration: URLSessionConfiguration, options: NWProtocolTLS.Options) {
    configuration.tlsMinimumSupportedProtocolVersion = .TLSv10
    sec_protocol_options_set_min_tls_protocol_version(options.securityProtocolOptions, tls_protocol_version_t.TLSv11)
    SSLSetProtocolVersionMax(context, .sslProtocol3)
    let legacy = kTLSProtocol1
}

func compared(_ version: tls_protocol_version_t) throws {
  if version == .TLSv10 { allow(version) }
  if version != .TLSv11 { throw VersionError.old }
  if set(.TLSv10) == true { throw VersionError.old }
}
