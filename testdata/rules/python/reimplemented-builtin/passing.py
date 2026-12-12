def has_even(numbers):
    return any(number % 2 == 0 for number in numbers)


def first_even(numbers):
    for number in numbers:
        if number % 2 == 0:
            return number
    return None


def same_answer(numbers):
    for number in numbers:
        if number:
            return True
    return True


def with_else(numbers):
    for number in numbers:
        if number:
            return True
        else:
            print(number)
    return False


def two_steps(numbers):
    for number in numbers:
        print(number)
        if number:
            return True
    return False


# for number in numbers: if number: return True
TEXT = "for number in numbers: return True"
