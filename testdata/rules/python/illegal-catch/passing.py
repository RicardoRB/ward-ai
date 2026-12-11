try:
    value = 1
except (OSError, ValueError) as error:
    raise
# except Exception as error:
_quoted = 'except Exception as error:'
