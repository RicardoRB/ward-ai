class modes:
    @staticmethod
    def CBC(iv):
        return iv


FIXED = modes.CBC(b"0000000000000000")
