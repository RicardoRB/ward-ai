def f():
    """Short summary.

    https://example.org/a/very/long/link/that/has/no/blank/in/it/at/all
    """


# short comment
TEXT = "a string that is longer than forty characters and is no documentation"
VALUE = compute_a_rather_long_expression_name(first_argument, second_argument)  # type: ignore[no-any-return]
OTHER = compute_a_rather_long_expression_name(first_argument, second_argument)  # noqa: E501 long
