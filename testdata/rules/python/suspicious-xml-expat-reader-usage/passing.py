import xml.sax.expatreader


def build(factory):
    note = "xml.sax.expatreader.create_parser()"
    # xml.sax.expatreader.create_parser()
    return factory.create_parser(), note


def create_parser():
    return None


def other():
    return create_parser()
