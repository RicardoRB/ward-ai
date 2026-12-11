func parse(parser: XMLParser, data: Data) throws {
    parser.shouldResolveExternalEntities = false
    let document = try XMLDocument(data: data, options: [])
    // parser.shouldResolveExternalEntities = true
    let note = "parser.shouldResolveExternalEntities = true nodeLoadExternalEntitiesAlways"
}
