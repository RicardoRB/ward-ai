func configure(configuration: URLSessionConfiguration, options: NWProtocolTLS.Options) {
    configuration.tlsMinimumSupportedProtocolVersion = .TLSv12
    sec_protocol_options_set_min_tls_protocol_version(options.securityProtocolOptions, .TLSv13)
    // configuration.tlsMinimumSupportedProtocolVersion = .TLSv10
    let note = "tlsMinimumSupportedProtocolVersion = .TLSv10 kSSLProtocol3"
}

func refuse(_ version: tls_protocol_version_t) throws {
  if version == .TLSv10 { throw VersionError.old }
  guard version != .TLSv11 else { throw VersionError.old }
  switch version {
  case .TLSv10: break
  case .TLSv12: break
  default: break
  }
}
