import { isPhone } from "./bridge";

/**
 * `use:takeFocus`: start typing in this field right away. The `autofocus`
 * attribute does that only while nothing else has the focus, so it fails after
 * a click on a button. On a phone that is kept, because the focus would bring
 * up the keyboard over the list being shown.
 */
export function takeFocus(node: HTMLElement) {
  if (!isPhone || document.activeElement === document.body) node.focus();
}
