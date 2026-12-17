class Service {
  void run(Object user) {
    logger.atInfo().log("user %s", user.toString());
  }
}
