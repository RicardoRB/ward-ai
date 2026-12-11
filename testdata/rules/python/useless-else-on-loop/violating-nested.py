def count(options, rows):
    total = 0
    for option in options:
        for row in rows:
            if row.bad(option):
                break
        total += 1
    else:
        total = -1
    return total
