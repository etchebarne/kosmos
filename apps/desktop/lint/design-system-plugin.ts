/*
 * An oxlint plugin that keeps renderer code on the design system: semantic color tokens, the type
 * and spacing scales, and the depth utilities. It reads every string, so class lists in JSX, `cn`
 * and `cva` calls are covered alike, and so are inline style values.
 */
import { readFileSync } from "node:fs";
import { type Check, type CheckContext, colorTokensIn, DESIGN_SYSTEM_CHECKS } from "./design-system-checks.ts";
import { candidateClasses, utilityOf } from "./utility-classes.ts";

interface StringNode {
  readonly type: string;
  readonly value?: unknown;
  readonly cooked?: string | null;
}

interface RuleContext {
  report(descriptor: { node: unknown; message: string }): void;
}

const context: CheckContext = {
  colorTokens: colorTokensIn(readFileSync(new URL("../src/renderer/index.css", import.meta.url), "utf8")),
};

function ruleFor(check: Check) {
  return {
    create(rule: RuleContext) {
      const inspect = (node: unknown, text: string) => {
        for (const word of candidateClasses(text)) {
          const message = check(word, utilityOf(word), context);
          if (message) rule.report({ node, message });
        }
      };
      return {
        Literal: (node: StringNode) => typeof node.value === "string" && inspect(node, node.value),
        TemplateElement: (node: { value: StringNode }) => inspect(node, node.value.cooked ?? ""),
      };
    },
  };
}

export default {
  meta: { name: "design-system" },
  rules: Object.fromEntries(Object.entries(DESIGN_SYSTEM_CHECKS).map(([name, check]) => [name, ruleFor(check)])),
};
