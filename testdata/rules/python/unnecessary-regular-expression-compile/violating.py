import re

re.compile(r"\d+").match("123")
re.compile(pattern, re.IGNORECASE).search(text)
parts = re.compile(",").split(line)
cleaned = re.compile("a").sub("b", text)
