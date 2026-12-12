def strip(name):
    if name.startswith("pre_"):
        name = name.removeprefix("pre_")
    if name.startswith("a_"):
        name = name[3:]
    if name.startswith("b_"):
        other = name[len("b_"):]
    note = 'if name.startswith("pre_"): name = name[len("pre_"):]'
    # if name.startswith("pre_"):
    #     name = name[len("pre_"):]
    return name
