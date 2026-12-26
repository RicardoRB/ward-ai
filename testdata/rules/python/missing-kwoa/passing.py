def f(a, *, b):
    return a


f(1, b=2)


def ask(method, *, headers, identity):
    return method, headers, identity


ask("GET", headers={}, identity=lambda d: f"key …{d[-6:]}")
ask("GET", headers={}, identity="clé")
ask(
    "GÉT",  # ← a note
    headers={"é": "ü"},
    identity="…",
)
