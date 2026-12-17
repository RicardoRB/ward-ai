class modes:
    @staticmethod
    def GCM(nonce, tag, min_tag_length):
        return nonce


SHORT = modes.GCM(b"n", b"t", min_tag_length=4)
