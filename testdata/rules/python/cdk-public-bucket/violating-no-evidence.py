def build(bucket_class, scope):
    return bucket_class.Bucket(scope, "First", public_read_access=True)
