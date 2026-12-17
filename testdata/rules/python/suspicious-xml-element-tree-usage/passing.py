import xml.etree.ElementTree
from defusedxml import ElementTree


def read(path, text):
    safe = ElementTree.parse(path)
    note = "xml.etree.ElementTree.parse(path)"
    # xml.etree.ElementTree.parse(path)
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
