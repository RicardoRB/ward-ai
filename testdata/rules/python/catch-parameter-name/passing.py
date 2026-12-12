try:
    pass
except ValueError as error:
    pass
except (KeyError, TypeError) as caught_error:
    pass
except OSError as e:
    pass
except Exception as _unused:
    pass
# except ValueError as Error: inside a comment
TEXT = "except ValueError as Error:"
