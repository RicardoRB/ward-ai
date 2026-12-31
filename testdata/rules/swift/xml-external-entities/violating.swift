func parse(parser: XMLParser, data: Data) throws {
    parser.shouldResolveExternalEntities = true
    let document = try XMLDocument(data: data, options: .nodeLoadExternalEntitiesAlways)
}

func switchedOn(options: inout XMLNode.Options) {
    options.insert(.nodeLoadExternalEntitiesAlways)
    let all: XMLNode.Options = [.nodeLoadExternalEntitiesAlways]
    let rest = XMLNode.Options.nodeLoadExternalEntitiesAlways.subtracting(options)
    options.remove(make(.nodeLoadExternalEntitiesAlways))
}
