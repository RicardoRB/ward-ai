import argon2
from argon2 import PasswordHasher


def build():
    first = PasswordHasher(time_cost=1)
    second = argon2.PasswordHasher(memory_cost=8192)
    return first, second
