"0.0.0.0"


def serve(app, port):
    app.run(host="0.0.0.0")  # <-
    server = Server(("0.0.0.0", port))  # <-
    options = {"host": "0.0.0.0"}  # <-
    return options == make(address="0.0.0.0")  # <-
