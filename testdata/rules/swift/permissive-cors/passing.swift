func configure(app: Application) {
    let tight = CORSMiddleware.Configuration(allowedOrigin: .custom("https://example.com"), allowedMethods: [.GET])
    let same = CORSMiddleware.Configuration(allowedOrigin: .originBased, allowedMethods: [.GET])
    let headers = ["Access-Control-Allow-Origin": "https://example.com"]
    // allowedOrigin: .all
    let note = "allowedOrigin: .all and .custom(\"*\")"
}
