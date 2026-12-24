/**
 * Checks an answer against its schema before any screen sees it: a member that is missing or of
 * another form is an answer that the console does not understand, never a broken screen. A member
 * that the schema does not name is ignored.
 */

import { SHAPES } from "../../generated/interface";

/** The shape of a value, as `scripts/generate/interface.mjs` writes it. */
export interface Shape {
  readonly ref?: string;
  readonly any?: readonly Shape[];
  readonly type?: string;
  readonly enum?: readonly string[];
  readonly pattern?: string;
  readonly minimum?: number;
  readonly items?: Shape;
  readonly required?: readonly string[];
  readonly members?: Readonly<Record<string, Shape>>;
}

const NAMED: Readonly<Record<string, Shape>> = SHAPES;

function isObject(value: unknown): value is Readonly<Record<string, unknown>> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function fitsString(value: unknown, shape: Shape): boolean {
  if (typeof value !== "string") return false;
  if (shape.enum !== undefined) return shape.enum.includes(value);
  return shape.pattern === undefined || new RegExp(shape.pattern, "u").test(value);
}

function fitsObject(value: unknown, shape: Shape): boolean {
  if (!isObject(value)) return false;
  return Object.entries(shape.members ?? {}).every(([name, member]) => {
    const present = Object.hasOwn(value, name) && value[name] !== undefined;
    return present ? fits(value[name], member) : shape.required?.includes(name) !== true;
  });
}

/** Whether a value has a shape. */
export function fits(value: unknown, shape: Shape): boolean {
  if (shape.ref !== undefined) {
    const named = NAMED[shape.ref];
    return named !== undefined && fits(value, named);
  }
  if (shape.any !== undefined) return shape.any.some((one) => fits(value, one));
  const items = shape.items ?? {};
  switch (shape.type) {
    case "string":
      return fitsString(value, shape);
    case "integer":
      return Number.isSafeInteger(value) && Number(value) >= (shape.minimum ?? Number.MIN_SAFE_INTEGER);
    case "boolean":
      return typeof value === "boolean";
    case "null":
      return value === null;
    case "array":
      return Array.isArray(value) && value.every((one) => fits(one, items));
    case "map":
      return isObject(value) && Object.values(value).every((one) => fits(one, items));
    case "object":
      return fitsObject(value, shape);
    default:
      return false;
  }
}
