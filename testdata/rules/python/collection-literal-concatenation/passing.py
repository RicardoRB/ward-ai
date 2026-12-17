first = [1, *rest]
second = rest + more
third = "text" + "more"
fourth = [x for x in rest]
fifth = 1 + 2
sixth = [item.title for item in rest] + more
seventh = more + [item.title for item in rest if item]
eighth = [("", "")] + [
    (str(lang), names.get(str(lang))) for lang in langs
]
ninth = [("", "")] + [(bracket.id, f"{bracket.name}") for bracket in rest]
