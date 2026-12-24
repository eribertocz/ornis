// Checks a value against a schema of the document of the interface, so that the invented server
// says only what the document says. It is another reading of the document than that of the client.

/** What does not fit, as a list of sentences; empty when everything does. */
export function problems(document, schema, value, at = "$") {
  if (schema.$ref) return problems(document, document.components.schemas[schema.$ref.split("/").at(-1)], value, at);
  if (schema.allOf) return schema.allOf.flatMap((one) => problems(document, one, value, at));
  if (schema.oneOf) {
    const fitting = schema.oneOf.filter((one) => problems(document, one, value, at).length === 0);
    return fitting.length === 1 ? [] : [`${at} fits ${fitting.length} of its schemas`];
  }
  const type = typeOf(value);
  const types = [schema.type ?? type].flat();
  if (!types.includes(type)) return [`${at} is ${type}, not ${types.join(" or ")}`];
  if (value === null) return [];
  if (schema.enum && !schema.enum.includes(value)) return [`${at} is ${value}, not of the list`];
  if (schema.pattern && !new RegExp(schema.pattern, "u").test(value)) return [`${at} is not of the form ${schema.pattern}`];
  if (schema.minimum !== undefined && value < schema.minimum) return [`${at} is less than ${schema.minimum}`];
  if (schema.format === "date-time" && Number.isNaN(Date.parse(value))) return [`${at} is no date`];
  if (type === "array" && value.length < (schema.minItems ?? 0)) return [`${at} has ${value.length} items`];
  if (type === "array") return value.flatMap((one, index) => problems(document, schema.items, one, `${at}[${index}]`));
  return type === "object" ? members(document, schema, value, at) : [];
}

function typeOf(value) {
  if (value === null) return "null";
  if (Array.isArray(value)) return "array";
  if (typeof value === "number") return Number.isInteger(value) ? "integer" : "number";
  return typeof value;
}

function members(document, schema, value, at) {
  const missing = (schema.required ?? []).filter((name) => !Object.hasOwn(value, name)).map((name) => `${at}.${name} is missing`);
  const known = Object.entries(value).flatMap(([name, member]) => {
    const own = schema.properties?.[name] ?? schema.additionalProperties;
    return own ? problems(document, own, member, `${at}.${name}`) : [`${at}.${name} is not in the document`];
  });
  return [...missing, ...known];
}
