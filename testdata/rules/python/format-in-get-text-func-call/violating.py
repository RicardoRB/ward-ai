def greet(name):
    print(_("hello {}".format(name)))
    print(ngettext("one {}".format(name), "many", 2))
