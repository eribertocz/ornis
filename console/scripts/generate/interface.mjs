// The client of the HTTP interface, generated from its document (ARC-3.1, ARC-3.2): the type of
// each schema, the shape that the browser checks each answer against, and every operation with its
// method, its path and its permission.

const HEADER = "// Generated from crates/ornis-console/openapi.json. Do not edit.\n";
const METHODS = ["get", "put", "post", "delete"];

const nameOf = (reference) => reference.split("/").at(-1);

/** The TypeScript type of a schema. */
export function typeOf(schema) {
  if (schema.$ref) return nameOf(schema.$ref);
  if (schema.allOf) return schema.allOf.map(typeOf).join(" & ");
  if (schema.oneOf) return schema.oneOf.map(typeOf).join(" | ");
  if (schema.enum) return schema.enum.map((value) => JSON.stringify(value)).join(" | ");
  if (Array.isArray(schema.type)) {
    return schema.type.map((type) => typeOf({ ...schema, type })).join(" | ");
  }
  if (schema.type === "integer") return "number";
  if (schema.type === "array") return `readonly (${typeOf(schema.items)})[]`;
  if (schema.type === "object") return objectType(schema);
  return schema.type;
}

function objectType(schema) {
  if (!schema.properties) return `Readonly<Record<string, ${typeOf(schema.additionalProperties)}>>`;
  const members = Object.entries(schema.properties).map(([name, member]) => {
    const optional = schema.required.includes(name) ? "" : "?";
    return `readonly ${name}${optional}: ${typeOf(member)};`;
  });
  return `{ ${members.join(" ")} }`;
}

/** The shape of a schema: what `shape.ts` checks, without the descriptions. */
export function shapeOf(schema) {
  if (schema.$ref) return { ref: nameOf(schema.$ref) };
  if (schema.allOf) return shapeOf(schema.allOf[0]);
  if (schema.oneOf) return { any: schema.oneOf.map(shapeOf) };
  if (Array.isArray(schema.type)) {
    return { any: schema.type.map((type) => shapeOf({ ...schema, type })) };
  }
  if (schema.enum) return { type: "string", enum: schema.enum };
  if (schema.type === "array") return { type: "array", items: shapeOf(schema.items), ...(schema.minItems ? { least: schema.minItems } : {}) };
  if (schema.type === "object" && schema.properties) {
    const members = Object.entries(schema.properties).map(([key, member]) => [key, shapeOf(member)]);
    return { type: "object", required: schema.required, members: Object.fromEntries(members) };
  }
  if (schema.type === "object") return { type: "map", items: shapeOf(schema.additionalProperties) };
  const shape = { type: schema.type };
  if (schema.type === "string" && schema.pattern) shape.pattern = schema.pattern;
  if (schema.format) shape.format = schema.format;
  if (schema.type === "integer" && schema.minimum !== undefined) shape.minimum = schema.minimum;
  return shape;
}

const firstSentence = (text) => text.replaceAll("*/", "").trim();

/** Every operation of a document: `[operationId, method, path, operation]`. */
export function operationsOf(document) {
  return Object.entries(document.paths).flatMap(([path, item]) =>
    METHODS.filter((method) => item[method]).map((method) => [
      item[method].operationId,
      method.toUpperCase(),
      path,
      item[method],
    ]),
  );
}

/** The schema of the answer of an operation, or null when it has no body. */
function answerOf(operation) {
  const success = Object.entries(operation.responses).find(([status]) => status.startsWith("2"));
  const schema = success?.[1].content?.["application/json"]?.schema;
  return schema ? nameOf(schema.$ref) : null;
}

/** The source of the generated module. */
export function moduleOf(document) {
  const schemas = Object.entries(document.components.schemas);
  const types = schemas.map(
    ([name, schema]) => `/** ${firstSentence(schema.description)} */\nexport type ${name} = ${typeOf(schema)};\n`,
  );
  const answers = schemas.map(([name]) => `  readonly ${name}: ${name};\n`).join("");
  const shapes = Object.fromEntries(schemas.map(([name, schema]) => [name, shapeOf(schema)]));
  const operations = operationsOf(document).map(([identifier, method, path, operation]) => {
    const answer = answerOf(operation);
    return `  ${identifier}: { method: "${method}", path: "${path}", answer: ${JSON.stringify(answer)} },\n`;
  });
  return [
    HEADER,
    ...types,
    `/** Every schema by its name. */\nexport interface Schemas {\n${answers}}\n`,
    `/** The shape of every schema. */\nexport const SHAPES = ${JSON.stringify(shapes)} as const;\n`,
    `/** Every operation. */\nexport const OPERATIONS = {\n${operations.join("")}} as const;\n`,
  ].join("\n");
}
