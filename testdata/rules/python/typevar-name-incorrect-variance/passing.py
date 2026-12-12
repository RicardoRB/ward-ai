from typing import TypeVar
T_co = TypeVar("T_co", covariant=True)
C_contra = TypeVar("C_contra", contravariant=True)
T = TypeVar("T")
# T = TypeVar("T", covariant=True)
_quoted = 'T = TypeVar("T", covariant=True)'
