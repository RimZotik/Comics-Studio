import { useEffect, type RefObject } from "react";

// Smooth discrete wheel notches. Leave trackpad inertia and browser zoom alone.
export function useSmoothWheel(
  ref: RefObject<HTMLElement | null>,
  enabled = true,
) {
  useEffect(() => {
    const node = ref.current;
    if (!node || !enabled) return;
    let frame = 0,
      target = 0,
      last = 0;
    const stop = () => {
      if (frame) cancelAnimationFrame(frame);
      frame = 0;
    };
    const step = (time: number) => {
      const dt = Math.max(1, Math.min(50, time - last));
      last = time;
      const distance = target - node.scrollTop;
      if (Math.abs(distance) < 2) {
        node.scrollTop = target;
        frame = 0;
        return;
      }
      const amount = Math.max(1, Math.abs(distance) * (1 - Math.exp(-dt / 55)));
      const previous = node.scrollTop;
      node.scrollTop += Math.sign(distance) * amount;
      frame = node.scrollTop === previous ? 0 : requestAnimationFrame(step);
    };
    const wheel = (event: WheelEvent) => {
      if (
        event.ctrlKey ||
        event.shiftKey ||
        !event.cancelable ||
        !event.deltaY ||
        Math.abs(event.deltaX) > Math.abs(event.deltaY)
      )
        return;
      if (!event.deltaMode && Math.abs(event.deltaY) < 32) {
        stop();
        return;
      }
      const range = node.scrollHeight - node.clientHeight;
      if (range <= 0) return;
      event.preventDefault();
      const delta =
        event.deltaY *
        (event.deltaMode === 1
          ? 36
          : event.deltaMode === 2
            ? node.clientHeight
            : 1.75);
      if (!frame || (target - node.scrollTop) * delta < 0)
        target = node.scrollTop;
      target = Math.min(range, Math.max(0, target + delta));
      if (window.matchMedia?.("(prefers-reduced-motion: reduce)").matches) {
        stop();
        node.scrollTop = target;
        return;
      }
      if (!frame) {
        last = performance.now();
        frame = requestAnimationFrame(step);
      }
    };
    node.addEventListener("wheel", wheel, { passive: false });
    node.addEventListener("pointerdown", stop);
    node.addEventListener("keydown", stop);
    return () => {
      stop();
      node.removeEventListener("wheel", wheel);
      node.removeEventListener("pointerdown", stop);
      node.removeEventListener("keydown", stop);
    };
  }, [enabled, ref]);
}
