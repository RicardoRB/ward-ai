class Service {
  void run(String user) {
    logger.atInfo().per(user).log("seen");
  }
}
