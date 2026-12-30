class Config:
    def __init__(self):
        self.host = "localhost"
        self.port = 8080
        self.debug = False

    def address(self):
        return self.host


Config().verbose = True


from violating_peer import Options, Registry
import violating_peer


def extend(options: Options):
    options.added_to_annotated = True


Registry.added_to_imported_class = True
Options().added_to_imported_instance = True
violating_peer.added_to_module = True

from violating_peer import current_options

current_options.added_to_shared_instance = True
