func configure(configuration: URLSessionConfiguration, options: NWProtocolTLS.Options) {
    configuration.tlsMinimumSupportedProtocolVersion = .TLSv12
    sec_protocol_options_set_min_tls_protocol_version(options.securityProtocolOptions, .TLSv13)
    // configuration.tlsMinimumSupportedProtocolVersion = .TLSv10
    let note = "tlsMinimumSupportedProtocolVersion = .TLSv10 kSSLProtocol3"
}
