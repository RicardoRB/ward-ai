super().__init__()


def check(users):
    super = users.create_superuser("super")
    assert super.is_active
# super.__init__()
_quoted = 'super.__init__()'
