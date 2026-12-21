def validate(options):
    if options.get("host") is None:
        raise ValueError("host is missing")
    if options.get("port") is None:
        raise ValueError("port is missing")
    if options.get("user") is None:
        raise ValueError("user is missing")
    if options.get("password") is None:
        raise ValueError("password is missing")
    if options.get("database") is None:
        raise ValueError("database is missing")


def with_statements_between(log, value):
    if value > 1:
        log.info("one")
        log.flush()
    log.info("between")
    if value > 2:
        log.info("two")
        log.flush()
    if value > 3:
        log.info("three")
        log.flush()
    if value > 4:
        log.info("four")
        log.flush()


class Form:
    def check(self, data):
        for field in data:
            if field.a:
                self.errors.append("a")
                self.failed = True
            if field.a:
                self.errors.append("b")
                self.failed = True
            if field.a:
                self.errors.append("c")
                self.failed = True
            if field.a:
                self.errors.append("d")
                self.failed = True
