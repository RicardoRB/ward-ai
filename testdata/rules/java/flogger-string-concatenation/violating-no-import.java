class Service {
  void run(String user) {
    logger.atInfo().log("user " + user + " done");
  }
}
