"""Validation of `spec/platform/dependencies.json` against its schema (DEP-1.1, CIN-3.3).

Scripts of CI use only the standard library (ENG-1.1), so this is a validator of the keywords
`dependencies-1.schema.json` uses: `type`, `const`, `enum`, `pattern`, `minLength`,
`minItems`, `required`, `properties`, `additionalProperties` (`false` only), `items`, `oneOf`
and `$ref` to `#/$defs/…`. A schema with any other keyword is refused, so that a keyword added
to the schema is never ignored silently.
"""

import re

KNOWN = {
    "$schema", "$id", "title", "description", "$defs", "type", "const", "enum", "pattern", "minLength",
    "minItems", "required", "properties", "additionalProperties", "items", "oneOf", "$ref",
}
TYPES = {
    "object": lambda value: isinstance(value, dict),
    "array": lambda value: isinstance(value, list),
    "string": lambda value: isinstance(value, str),
    "integer": lambda value: isinstance(value, int) and not isinstance(value, bool),
    "boolean": lambda value: isinstance(value, bool),
    "null": lambda value: value is None,
}


class SchemaUnsupported(Exception):
    """The schema uses a keyword this validator does not know."""


def resolved(schema, root):
    """The schema a `$ref` points to, or the schema itself."""
    reference = schema.get("$ref")
    if reference is None:
        return schema
    if not reference.startswith("#/$defs/"):
        raise SchemaUnsupported(reference)
    return resolved(root["$defs"][reference.removeprefix("#/$defs/")], root)


def scalar_errors(schema, value, pointer):
    """The errors of the keywords that look at the value itself."""
    errors = []
    if "type" in schema and not TYPES[schema["type"]](value):
        errors.append(f"{pointer}: not of type {schema['type']}")
    if "const" in schema and value != schema["const"]:
        errors.append(f"{pointer}: not {schema['const']!r}")
    if "enum" in schema and value not in schema["enum"]:
        errors.append(f"{pointer}: not one of {schema['enum']}")
    if isinstance(value, str) and "pattern" in schema and not re.search(schema["pattern"], value):
        errors.append(f"{pointer}: does not match {schema['pattern']}")
    if isinstance(value, str) and len(value) < schema.get("minLength", 0):
        errors.append(f"{pointer}: shorter than {schema['minLength']}")
    return errors


def object_errors(schema, value, pointer, root):
    """The errors of the keywords of an object."""
    errors = [f"{pointer}: no member {name}" for name in schema.get("required", []) if name not in value]
    properties = schema.get("properties", {})
    if schema.get("additionalProperties") is False:
        errors.extend(f"{pointer}/{name}: not allowed" for name in value if name not in properties)
    for name, member in value.items():
        if name in properties:
            errors.extend(errors_of(properties[name], member, f"{pointer}/{name}", root))
    return errors


def errors_of(schema, value, pointer, root):
    """Every error of a value against a schema, each as `<JSON Pointer>: <reason>`."""
    unknown = set(schema) - KNOWN
    if unknown or schema.get("additionalProperties", False) is not False:
        raise SchemaUnsupported(sorted(unknown) or "additionalProperties")
    schema = resolved(schema, root)
    errors = scalar_errors(schema, value, pointer)
    if isinstance(value, dict):
        errors.extend(object_errors(schema, value, pointer, root))
    if isinstance(value, list):
        if len(value) < schema.get("minItems", 0):
            errors.append(f"{pointer}: fewer than {schema['minItems']} items")
        if "items" in schema:
            for index, item in enumerate(value):
                errors.extend(errors_of(schema["items"], item, f"{pointer}/{index}", root))
    if "oneOf" in schema:
        matching = [choice for choice in schema["oneOf"] if not errors_of(choice, value, pointer, root)]
        if len(matching) != 1:
            errors.append(f"{pointer}: matches {len(matching)} of the choices of oneOf, not 1")
    return errors


def validation_errors(schema, document):
    """Every error of a document against its schema; none when it is valid."""
    return errors_of(schema, document, "", schema)
