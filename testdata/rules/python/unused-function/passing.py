__all__ = ["exported"]


def exported():
    return 1


def helper():
    return exported()


class Service:
    def run(self):
        return helper()


Service().run()


def user_context(request):
    return {}


CONTEXT_PROCESSORS = ["app.context_processors.user_context"]


from alembic import op


def upgrade():
    op.drop_table("old")


def downgrade():
    op.create_table("old")


def load_by_entry_point():
    return 1


def load_with_arguments(first, second):
    return first + second


def load_by_plain_name():
    return 3


LOADERS = [
    "package.module:load_by_entry_point",
    'load_with_arguments("a", "b")',
    "load_by_plain_name",
]
