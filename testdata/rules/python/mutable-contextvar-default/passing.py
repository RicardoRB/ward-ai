import contextvars
v = contextvars.ContextVar("v", default=None)
# v = contextvars.ContextVar("v", default=[])
_quoted = 'v = contextvars.ContextVar("v", default=[])'
