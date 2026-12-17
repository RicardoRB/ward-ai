import os as operating_system

from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from typing_extensions import override as override
else:
    def override(f):
        return f
# import os as os
_quoted = 'import os as os'
