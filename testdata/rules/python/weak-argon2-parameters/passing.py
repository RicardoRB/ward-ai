import argon2
from argon2 import PasswordHasher


def build(cost):
    first = PasswordHasher(time_cost=3, memory_cost=65536)
    second = argon2.PasswordHasher(memory_cost=19456, time_cost=2)
    third = PasswordHasher(time_cost=cost)
    fourth = PasswordHasher()
    return first, second, third, fourth


# PasswordHasher(time_cost=1)
NOTE = "PasswordHasher(time_cost=1)"
