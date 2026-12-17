import xml.dom.expatbuilder
from defusedxml import ElementTree


def read(path, text):
    safe = ElementTree.parse(path)
    note = "xml.dom.expatbuilder.parse(path)"
    # xml.dom.expatbuilder.parse(path)
    return safe, note


def parse(path):
    return path


def other(path):
    return parse(path)


class Holder:
    def parse(self, path):
        return path

    def go(self, path):
        return self.parse(path)
