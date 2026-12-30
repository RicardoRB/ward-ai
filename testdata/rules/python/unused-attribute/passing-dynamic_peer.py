import inspect


class RemoteBase:
    def export(self):
        return dict(self.__dict__)


class RemoteChild:
    pass


class RemoteRecord:
    pass


class RemoteReport(RemoteRecord):
    pass


class RemoteState:
    pass


shared_state = RemoteState()


class ViewedElsewhere:
    pass


shared_viewed = ViewedElsewhere()


class ListedElsewhere:
    pass


def list_members():
    return inspect.getmembers(ListedElsewhere())


def show_viewed():
    return vars(shared_viewed)


flags = ViewedElsewhere
