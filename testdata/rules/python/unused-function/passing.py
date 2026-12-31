__all__ = ["exported"]


def exported():
    return 1


def helper():
    return exported()


class Service:
    def run(self):
        return helper()


Service().run()


def user_context(request: object):
    return {}


CONTEXT_PROCESSORS = ["app.context_processors.user_context"]


from alembic import op


def upgrade():
    op.drop_table("old")


def downgrade():
    op.create_table("old")


def load_by_entry_point():
    return 1


LOADERS = [
    "package.module:load_by_entry_point",
]


def load_worker():
    return 2


def load_worker_with(queue):
    return queue


def called_by_compiled_code():
    return 4


def imported_by_compiled_code():
    return 5
