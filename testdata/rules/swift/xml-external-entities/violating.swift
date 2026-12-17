func parse(parser: XMLParser, data: Data) throws {
    parser.shouldResolveExternalEntities = true
    let document = try XMLDocument(data: data, options: .nodeLoadExternalEntitiesAlways)
}
