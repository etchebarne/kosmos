import type { ComponentProps, ElementType, ReactNode } from "react";

/**
 * A UI SDK part's props with a plain `className` and `children`. Parts also take functions of their
 * state there, which `cn` can't merge; wrappers style state through `data-*` variants instead.
 */
export type StyledPartProps<Part extends ElementType> = Omit<ComponentProps<Part>, "className" | "children"> & {
  readonly className?: string;
  readonly children?: ReactNode;
};
