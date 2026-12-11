import logging


class Local:
    def warn(self, *rest):
        return 1


other = Local()
other.warn('careful')
text = "logging.warn('careful')"  # logging.warn('careful')
text2 = """logging.warn('careful')"""
