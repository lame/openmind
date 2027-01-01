import {
  AST_NODE_TYPES,
  ESLintUtils,
  type TSESLint,
  type TSESTree,
} from '@typescript-eslint/utils';
import { isExpression, type Type, type TypeChecker, TypeFlags } from 'typescript';

const CALCULATES = new Set(['+', '-', '*', '/', '%', '**']);
/** They round, or take the type away. */
const FUNCTIONS = new Set(['Number', 'parseFloat', 'parseInt']);
const METHODS = new Set(['toFixed', 'toPrecision', 'toExponential', 'toLocaleString']);

/** A plain number, also where it may be missing. */
const isPlain = (type: Type): boolean =>
  type.isUnion()
    ? !type.types.some(isMarked) && type.types.some(isPlain)
    : (type.flags & TypeFlags.Number) !== 0;

const MESSAGE =
  'Amounts are calculated with the functions of cents.ts, and written with those of money.ts.';

const PLAIN = 'This makes an amount a plain number again. Take `Cents` there.';

const isMarked = (type: Type): boolean =>
  type.isIntersection() && type.getProperties().some(({ name }) => name.startsWith('__@unit@'));

/** The mark of `Cents` in cents.ts, also where the amount may be missing. */
const isMoney = (type: Type): boolean =>
  type.isUnion() ? type.types.some(isMarked) : isMarked(type);

const rounds = ({ callee }: TSESTree.CallExpression): boolean =>
  callee.type === AST_NODE_TYPES.Identifier
    ? FUNCTIONS.has(callee.name)
    : callee.type === AST_NODE_TYPES.MemberExpression &&
      callee.object.type === AST_NODE_TYPES.Identifier &&
      callee.object.name === 'Math';

type Check = (node: TSESTree.Node, ...parts: readonly TSESTree.Node[]) => void;

/** Every way to calculate, and what it takes. */
const calculating = (check: Check): TSESLint.RuleListener => ({
  BinaryExpression(node) {
    if (CALCULATES.has(node.operator)) {
      check(node, node.left, node.right);
    }
  },
  AssignmentExpression(node) {
    if (CALCULATES.has(node.operator.slice(0, -1))) {
      check(node, node.left, node.right);
    }
  },
  UpdateExpression(node) {
    check(node, node.argument);
  },
  UnaryExpression(node) {
    if (['-', '+', '~'].includes(node.operator)) {
      check(node, node.argument);
    }
  },
  CallExpression(node) {
    const { callee } = node;
    if (rounds(node)) {
      check(node, ...node.arguments);
    }
    if (
      callee.type === AST_NODE_TYPES.MemberExpression &&
      callee.property.type === AST_NODE_TYPES.Identifier &&
      METHODS.has(callee.property.name)
    ) {
      check(node, callee.object);
    }
  },
});

/** No amount is calculated with as a plain number, because the result could be a part of a cent. */
export const exactMoney: Omit<TSESLint.RuleModule<'calculated' | 'plain'>, 'defaultOptions'> = {
  meta: { type: 'problem', schema: [], messages: { calculated: MESSAGE, plain: PLAIN } },
  create(context) {
    const services = ESLintUtils.getParserServices(context);
    const checker: TypeChecker = services.program.getTypeChecker();
    /** Of several that are spread, what each of them is. */
    const typeOf = (part: TSESTree.Node): Type => {
      const found = services.getTypeAtLocation(
        part.type === AST_NODE_TYPES.SpreadElement ? part.argument : part,
      );
      const type = checker.getBaseConstraintOfType(found) ?? found;
      return part.type === AST_NODE_TYPES.SpreadElement
        ? (type.getNumberIndexType() ?? type)
        : type;
    };
    const check: Check = (node, ...parts) => {
      if (parts.some((part) => isMoney(typeOf(part)))) {
        context.report({ node, messageId: 'calculated' });
      }
    };
    /** Where a plain number is wanted: an argument, a variable or a field with a type of its own. */
    const keeps = (node: TSESTree.Expression) => {
      const place = services.esTreeNodeToTSNodeMap.get(node);
      const wanted = isExpression(place) ? checker.getContextualType(place) : undefined;
      if (wanted !== undefined && isPlain(wanted) && isMoney(typeOf(node))) {
        context.report({ node, messageId: 'plain' });
      }
    };
    return {
      ':matches(CallExpression, NewExpression) > .arguments': keeps,
      'VariableDeclarator > .init': keeps,
      'Property > .value': keeps,
      'ReturnStatement > .argument': keeps,
      'ArrowFunctionExpression > .body': keeps,
      'JSXExpressionContainer > .expression': keeps,
      ...calculating(check),
    };
  },
};
