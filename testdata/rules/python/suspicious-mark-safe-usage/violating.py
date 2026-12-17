from django.utils.safestring import mark_safe

html = mark_safe(text)
later = mark_safe("<b>" + text)
