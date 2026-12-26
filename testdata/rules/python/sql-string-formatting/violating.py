def percent(cursor, name):
    cursor.execute("select * from users where name = '%s'" % name)


def concat(cursor, name):
    cursor.execute("select * from users where name = '" + name + "'")


def fstring(cursor, name):
    cursor.execute(f"select * from users where name = '{name}'")


def method(cursor, name):
    cursor.execute("select * from users where name = '{}'".format(name))


def quoted_and_raw(cursor, connection, column, value):
    cursor.execute("SELECT %s FROM t WHERE x = '%s'" % (connection.ops.quote_name(column), value))


def quoted_then_raw(cursor, connection, column, value):
    cursor.execute("SELECT %s FROM t" % connection.ops.quote_name(column) + value)


def quote_of_another_object(cursor, helper, column):
    cursor.execute("SELECT %s FROM t" % helper.quote_name(column))


def joined_values(cursor, names):
    cursor.execute("SELECT 1 FROM t WHERE name IN (%s)" % ", ".join(names))


def format_with_raw(cursor, connection, column, value):
    cursor.execute("SELECT {} FROM t WHERE x = '{}'".format(connection.ops.quote_name(column), value))


def fstring_with_raw(cursor, connection, column, value):
    cursor.execute(f"SELECT {connection.ops.quote_name(column)} FROM t WHERE x = '{value}'")


def concatenation_with_raw(cursor, connection, column, value):
    cursor.execute("SELECT " + connection.ops.quote_name(column) + " FROM t WHERE x = " + value)



helper_quote = helper.quote_name


def alias_of_other_object(cursor, column):
    cursor.execute("SELECT %s FROM t" % helper_quote(column))


upper = str.upper


def alias_of_builtin(cursor, column):
    cursor.execute("SELECT %s FROM t" % upper(column))


rebound = connection.ops.quote_name
rebound = str.upper


def alias_rebound(cursor, column):
    cursor.execute("SELECT %s FROM t" % rebound(column))


shadowed = connection.ops.quote_name


def alias_shadowed(cursor, shadowed, column):
    cursor.execute("SELECT %s FROM t" % shadowed(column))


checked = connection.ops.quote_name


def alias_with_raw(cursor, value, column):
    cursor.execute("SELECT %s FROM t WHERE x = '%s'" % (checked(column), value))


def alias_format_with_raw(cursor, value, column):
    cursor.execute("SELECT {} FROM t WHERE x = '{}'".format(checked(column), value))


def alias_fstring_with_raw(cursor, value, column):
    cursor.execute(f"SELECT {checked(column)} FROM t WHERE x = '{value}'")


def alias_concatenation_with_raw(cursor, value, column):
    cursor.execute("SELECT " + checked(column) + " FROM t WHERE x = " + value)


qn = connection.ops.quote_name


def near_local_alias_of_a_builtin(cursor, column):
    qn = str.upper
    cursor.execute("SELECT %s FROM t" % qn(column))


def near_local_alias_of_an_unknown_object(cursor, column):
    qn = helper.quote_name
    cursor.execute("SELECT %s FROM t" % qn(column))


def near_local_alias_rebound(cursor, column):
    qn = connection.ops.quote_name
    qn = str.upper
    cursor.execute("SELECT %s FROM t" % qn(column))


def near_alias_shadowed_by_a_parameter(cursor, qn, column):
    cursor.execute("SELECT %s FROM t" % qn(column))


def near_alias_rebound_to_a_call(cursor, column):
    qn = make_quoter()
    cursor.execute("SELECT %s FROM t" % qn(column))


def near_one_quoted_one_raw(cursor, connection, column, value):
    qn = connection.ops.quote_name
    cursor.execute("SELECT %s FROM t WHERE x = '%s'" % (qn(column), value))


def near_module_alias_with_raw(cursor, column, value):
    cursor.execute("SELECT " + qn(column) + " FROM t WHERE x = " + value)


def stored_then_raw(cursor, connection, name):
    table = connection.ops.quote_name(name)
    table = name
    cursor.execute("SELECT COUNT(*) FROM %s" % table)


def stored_then_raw_in_a_branch(cursor, connection, name, x):
    table = connection.ops.quote_name(name)
    if x:
        table = name
    cursor.execute("SELECT COUNT(*) FROM %s" % table)


def stored_on_one_path(cursor, connection, name, x):
    qn = connection.ops.quote_name
    if x:
        t = qn(name)
    else:
        t = name
    cursor.execute(f"SELECT COUNT(*) FROM {t}")


def stored_then_appended(cursor, connection, name):
    table = connection.ops.quote_name(name)
    table += name
    cursor.execute("SELECT COUNT(*) FROM " + table)


def stored_parameter(cursor, connection, table):
    cursor.execute("SELECT COUNT(*) FROM %s" % table)


def stored_parameter_rebound(cursor, connection, table):
    table = connection.ops.quote_name(table)
    table = table + "x"
    cursor.execute("SELECT COUNT(*) FROM {}".format(table))


def stored_join_over_raw(cursor, connection, columns, name):
    qn = connection.ops.quote_name
    cols = ", ".join(c for c in columns)
    cursor.execute("SELECT %s FROM %s" % (cols, qn(name)))


def stored_join_of_mixed(cursor, connection, columns, name):
    qn = connection.ops.quote_name
    cols = ", ".join(qn(c) + name for c in columns)
    cursor.execute(f"SELECT {cols} FROM {qn(name)}")


class NotAnEditor(Base):
    def drop(self, table_name):
        self.execute("DROP TABLE %s" % self.quote_name(table_name))

    def drop_mapping(self, table_name):
        self.execute("DROP TABLE %(t)s" % {"t": self.quote_name(table_name)})


def outside_a_class(self, table_name):
    self.execute("DROP TABLE %s" % self.quote_name(table_name))


def mapping_with_an_unquoted_value(cursor, settings):
    cursor.execute("DROP TABLE %(t)s" % {"t": settings.table_name()})


def mapping_with_a_raw_parameter(cursor, connection, table_name, column_name):
    cursor.execute("ALTER TABLE %(t)s DROP %(c)s" % {"t": connection.ops.quote_name(table_name), "c": column_name})


def mapping_stored_with_a_raw_value(cursor, connection, name, other):
    params = {"dbname": connection.ops.quote_name(name), "owner": other}
    cursor.execute("CREATE DATABASE %(dbname)s OWNER %(owner)s" % params)


def mapping_stored_then_indexed(cursor, connection, name, other):
    params = {"dbname": connection.ops.quote_name(name)}
    params["owner"] = other
    cursor.execute("CREATE DATABASE %(dbname)s OWNER %(owner)s" % params)


def mapping_stored_then_updated(cursor, connection, name, other):
    params = {"dbname": connection.ops.quote_name(name)}
    params.update(owner=other)
    cursor.execute("CREATE DATABASE %(dbname)s OWNER %(owner)s" % params)


def mapping_stored_then_passed_on(cursor, connection, name, other):
    params = {"dbname": connection.ops.quote_name(name)}
    fill(params, other)
    cursor.execute("CREATE DATABASE %(dbname)s" % params)


def mapping_stored_then_rebound(cursor, connection, name, other):
    params = {"dbname": connection.ops.quote_name(name)}
    params = {"dbname": other}
    cursor.execute("CREATE DATABASE %(dbname)s" % params)


def mapping_stored_in_a_branch(cursor, connection, name, other, x):
    params = {"dbname": connection.ops.quote_name(name)}
    if x:
        params = {"dbname": other}
    cursor.execute("CREATE DATABASE %(dbname)s" % params)


def mapping_stored_that_is_a_parameter(cursor, params):
    cursor.execute("CREATE DATABASE %(dbname)s" % params)


def mapping_built_with_dict(cursor, connection, name):
    params = dict(dbname=name)
    cursor.execute("CREATE DATABASE %(dbname)s" % params)


def mapping_built_with_dict_inline(cursor, connection, name):
    cursor.execute("CREATE DATABASE %(dbname)s" % dict(dbname=name))


def mapping_built_by_a_comprehension(cursor, connection, names):
    params = {n: n for n in names}
    cursor.execute("CREATE DATABASE %(dbname)s" % params)


def mapping_of_a_raw_local(cursor, connection, name):
    raw = name
    params = {"dbname": raw}
    cursor.execute("CREATE DATABASE %(dbname)s" % params)


def mapping_with_a_concatenated_value(cursor, connection, name):
    cursor.execute("DROP %(t)s" % {"t": connection.ops.quote_name(name) + name})


def joined_dict_with_a_parameter_value(schema_editor, name, column, unique):
    options = {"column": column}
    if unique:
        options["unique"] = "true"
    schema_editor.execute("CREATE THING %s (%s)" % (schema_editor.quote_name(name), ", ".join(f"{k}={v}" for k, v in options.items())))


def joined_dict_with_a_raw_value_added(schema_editor, name, column, other):
    options = {"column": schema_editor.quote_name(column)}
    options["x"] = other
    schema_editor.execute("CREATE THING %s (%s)" % (schema_editor.quote_name(name), ", ".join(f"{k}={v}" for k, v in options.items())))


def joined_dict_with_a_non_literal_key(schema_editor, name, column, key):
    options = {"column": schema_editor.quote_name(column)}
    options[key] = schema_editor.quote_name(name)
    schema_editor.execute("CREATE THING %s (%s)" % (schema_editor.quote_name(name), ", ".join(f"{k}={v}" for k, v in options.items())))


def joined_with_an_outside_variable(schema_editor, name, column, other):
    options = {"column": schema_editor.quote_name(column)}
    schema_editor.execute("CREATE THING %s (%s)" % (schema_editor.quote_name(name), ", ".join(f"{k}={other}" for k, v in options.items())))


def joined_with_an_outside_variable_by_concatenation(schema_editor, name, column, other):
    options = {"column": schema_editor.quote_name(column)}
    schema_editor.execute("CREATE THING %s (%s)" % (schema_editor.quote_name(name), ", ".join(k + other for k, v in options.items())))


def joined_over_a_parameter(schema_editor, name, options):
    schema_editor.execute("CREATE THING %s (%s)" % (schema_editor.quote_name(name), ", ".join(f"{k}={v}" for k, v in options.items())))


def joined_dict_that_is_updated(schema_editor, name, column, other):
    options = {"column": schema_editor.quote_name(column)}
    options.update(x=other)
    schema_editor.execute("CREATE THING %s (%s)" % (schema_editor.quote_name(name), ", ".join(f"{k}={v}" for k, v in options.items())))


def joined_dict_that_is_passed_on(schema_editor, name, column, other):
    options = {"column": schema_editor.quote_name(column)}
    fill(options, other)
    schema_editor.execute("CREATE THING %s (%s)" % (schema_editor.quote_name(name), ", ".join(f"{k}={v}" for k, v in options.items())))


def joined_dict_that_is_deleted_from(schema_editor, name, column):
    options = {"column": schema_editor.quote_name(column)}
    del options["column"]
    schema_editor.execute("CREATE THING %s (%s)" % (schema_editor.quote_name(name), ", ".join(f"{k}={v}" for k, v in options.items())))


def joined_dict_merged_in_place(schema_editor, name, column, other):
    options = {"column": schema_editor.quote_name(column)}
    options |= other
    schema_editor.execute("CREATE THING %s (%s)" % (schema_editor.quote_name(name), ", ".join(f"{k}={v}" for k, v in options.items())))


def formatted_dict_with_a_raw_value_added(schema_editor, name, other):
    options = {"name": schema_editor.quote_name(name)}
    options["x"] = other
    schema_editor.execute("CREATE THING %(name)s %(x)s" % options)


def choices_with_a_value(conn, on, name):
    conn.execute(f"PRAGMA foreign_keys = {name if on else 'OFF'}")
    conn.execute(f"PRAGMA a = {'ON' if on else name if on else 'OFF'}")
    conn.execute("PRAGMA a = %s" % ("ON" if on else name))
    conn.execute(f"PRAGMA a = {'ON' if on else 'OFF'} {name}")
