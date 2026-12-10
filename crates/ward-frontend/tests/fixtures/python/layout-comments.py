#!/usr/bin/env python
# -*- coding: utf-8 -*-
"""Module docstring."""

# leading comment

class A:

    # comment before method
    def m(self):
        # only a comment first

        x = 1

            # oddly indented comment
        return x
    # dedented comment

    def n(self): return 1


if True:
    pass
    # comment at the end of a block
# comment at column zero
else:
    pass

value = (
    1 +
    2
)
call(
    a,
    b,
)
text = """multi
line""" + '''another
one'''
if a and \
   b:
    pass
