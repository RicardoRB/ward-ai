low = min(left, right)
low = left if left < other else right
low = left if left == right else right
low = left if left < right else left

# low = left if left < right else right
_quoted = 'low = left if left < right else right'
