func connect(config: Config) {
    open(host: "db", password: "hunter2")
    config.password = "hunter2"
    userPwd = "hunter2"
}
