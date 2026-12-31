// The check of the document of the interface (ARC-3.2): every operation states its permission and its
// errors, every example is of its schema, and every code and every text that it names exists.
import { operationsOf } from "../generate/interface.mjs";
import { problems } from "../../tests/server/schema.mjs";

const ROLES = new Set(["administrator", "auditor", "signed_in", "anyone"]);
const CONFIRMATION = "ORN_ACS_CONFIRMATION_REQUIRED";
/** What answers before there is a session, or after it. */
const OPEN = new Set(["signIn", "signedIn", "leaveProvider"]);

function permissionProblems(name, method, operation) {
  const permission = operation["x-permission"];
  const roles = permission?.roles ?? [];
  if (roles.length === 0 || typeof permission.confirmation !== "boolean") return [`${name} states no permission`];
  const unknown = roles.filter((role) => !ROLES.has(role)).map((role) => `${name} names the role ${role}`);
  const open = roles.includes("anyone") && !OPEN.has(name) ? [`${name} is open to anyone`] : [];
  const session = (operation.parameters ?? []).some((one) => one.$ref?.endsWith("/Session"));
  const unprotected = method !== "GET" && !session ? [`${name} changes something without the token of the session`] : [];
  return [...unknown, ...open, ...unprotected];
}

function errorProblems(name, operation, document) {
  const texts = Object.entries(operation.responses).map(([status, response]) => [status, response.$ref ? document.components.responses[response.$ref.split("/").at(-1)] : response]);
  const missing = OPEN.has(name) || operation.responses[401] || operation.responses[303] ? [] : [`${name} does not say what it answers without a session`];
  const confirms = texts.some(([, response]) => JSON.stringify(response).includes(CONFIRMATION));
  const confirmation = operation["x-permission"]?.confirmation && !confirms && !operation.responses[303] ? [`${name} does not say ${CONFIRMATION}`] : [];
  return [...missing, ...confirmation];
}

/** Every example of the document, with its schema and its name. */
function examplesOf(document) {
  const found = [];
  const visit = (node, at) => {
    if (node === null || typeof node !== "object") return;
    if (node.schema && Object.hasOwn(node, "example")) found.push([at, node.schema, node.example]);
    for (const [key, child] of Object.entries(node)) if (key !== "example") visit(child, `${at}/${key}`);
  };
  visit(document.paths, "paths");
  visit(document.components.responses, "responses");
  return found;
}

/** What is wrong in the document; `codes` is the registry of codes, `texts` has the known keys. */
export function interfaceProblems(document, codes, texts) {
  const operations = operationsOf(document);
  const names = operations.map(([name]) => name);
  const repeated = names.filter((name, index) => names.indexOf(name) !== index).map((name) => `${name} is there twice`);
  const own = operations.flatMap(([name, method, , operation]) => [...permissionProblems(name, method, operation), ...errorProblems(name, operation, document)]);
  const examples = examplesOf(document).flatMap(([at, schema, example]) => problems(document, schema, example).map((one) => `${at}: ${one}`));
  const written = JSON.stringify(document);
  const unknown = [...new Set(written.match(/ORN_[A-Z]+_[A-Z_]+/g))].filter((code) => !codes.includes(`\`${code}\``)).map((code) => `${code} is not a code of the registry`);
  const named = [...written.matchAll(/"text":"([a-z.-]+)"/g)].map((one) => one[1]);
  const absent = named.filter((key) => !texts.has(`${key}.happened`) && !texts.has(key)).map((key) => `${key} has no text`);
  return [...repeated, ...own, ...examples, ...unknown, ...absent];
}
