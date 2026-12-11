item = Item()
del item.size
delattr(item, name)
delattr(item, 'not an identifier')

# delattr(item, 'size')
_quoted = "delattr(item, 'size')"
