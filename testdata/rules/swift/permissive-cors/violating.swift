func configure(app: Application) {
    let open = CORSMiddleware.Configuration(allowedOrigin: .all, allowedMethods: [.GET])
    let star = CORSMiddleware.Configuration(allowedOrigin: .custom("*"), allowedMethods: [.GET])
    let headers = ["Access-Control-Allow-Origin": "*"]
}
