def find(sql):
    return Entry.objects.raw(sql), RawSQL(sql, [])
