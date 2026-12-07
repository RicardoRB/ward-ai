struct M {
    @Wrapper<String> var name: String
    @Field<String>("n") var n: String
    @Field("n") var plain: String
    @Wrapper<[String: Int]> var table: [String: Int]
}
