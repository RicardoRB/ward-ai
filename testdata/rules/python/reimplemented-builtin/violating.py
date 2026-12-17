def has_even(numbers):
    for number in numbers:
        if number % 2 == 0:
            return True
    return False


def all_positive(numbers):
    for number in numbers:
        if number <= 0:
            return False
    return True
