def pick(options, rows):
    chosen = None
    for option in options:
        for row in rows:
            if row.bad(option):
                break
        else:
            chosen = option
            break
    else:
        chosen = "fallback"
    return chosen
