def run(items):
    def show():
        return item

    for item in items:
        show()

    for other in items:
        def later():
            return other

        later()
