def greet(name, unused):
    return name + unused


def confirm(nonce):
    return f"confirm_email_{nonce}"


def show(name):
    print(f"📁{name}")


def accented(cafe, other):
    return f"é{cafe}{other}"
