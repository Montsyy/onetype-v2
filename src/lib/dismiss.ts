export function dismiss(node: HTMLElement, handler: () => void) {
  let current = handler;
  let pressed = false;
  const down = (event: PointerEvent) => {
    pressed = event.target === node && event.button === 0;
  };
  const click = (event: MouseEvent) => {
    if (pressed && event.target === node) current();
    pressed = false;
  };
  node.addEventListener("pointerdown", down);
  node.addEventListener("click", click);
  return {
    update(next: () => void) {
      current = next;
    },
    destroy() {
      node.removeEventListener("pointerdown", down);
      node.removeEventListener("click", click);
    },
  };
}
