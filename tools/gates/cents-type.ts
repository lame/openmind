import type { SchemaObject } from 'openapi-typescript';
import ts from 'typescript';

/** An amount is `Cents` in TypeScript too, and not any number. Everything else stays as it is. */
export function centsType(schema: SchemaObject): ts.TypeNode | undefined {
  if (schema.format !== 'cents') {
    return undefined;
  }
  const cents = ts.factory.createTypeReferenceNode('Cents');
  const types = 'type' in schema ? [schema.type].flat() : [];
  return types.includes('null')
    ? ts.factory.createUnionTypeNode([
        cents,
        ts.factory.createLiteralTypeNode(ts.factory.createNull()),
      ])
    : cents;
}
