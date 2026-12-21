import { useLayoutEffect, useRef } from "react";

import type { ViewState } from "../shared";
export function useReadingPosition(
  count: number | undefined,
  busy: string,
  error: string,
  view: ViewState,
) {
  const ref = useRef<HTMLElement>(null);
  const pinned = useRef(view.pinned ?? true);
  useLayoutEffect(() => {
    const node = ref.current!;
    if (!pinned.current) node.scrollTop = view.chatTop ?? 0;
    let width = node.clientWidth,
      height = node.clientHeight;
    let anchor: Element | undefined;
    let fraction = 0;
    const remember = () => {
      if (
        !height ||
        !width ||
        width !== node.clientWidth ||
        height !== node.clientHeight
      )
        return;
      pinned.current = node.scrollHeight - node.scrollTop - height < 12;
      if (pinned.current) return;
      const top = node.getBoundingClientRect().top;
      anchor = Array.from(node.children).find(
        (child) => child.getBoundingClientRect().bottom > top,
      );
      if (anchor) {
        const rect = anchor.getBoundingClientRect();
        fraction = (top - rect.top) / Math.max(1, rect.height);
      }
    };
    const restore = () => {
      if (!node.clientWidth || !node.clientHeight) return;
      width = node.clientWidth;
      height = node.clientHeight;
      if (pinned.current) node.scrollTop = node.scrollHeight;
      else if (anchor?.isConnected) {
        const rect = anchor.getBoundingClientRect();
        node.scrollTop +=
          rect.top - node.getBoundingClientRect().top + fraction * rect.height;
      }
    };
    if (!pinned.current && height > 0) remember();
    const observer =
      typeof ResizeObserver === "undefined"
        ? null
        : new ResizeObserver(restore);
    observer?.observe(node);
    node.addEventListener("scroll", remember);
    window.addEventListener("resize", restore);
    return () => {
      view.chatTop = node.scrollTop;
      view.pinned =
        node.clientHeight > 0
          ? node.scrollHeight - node.scrollTop - node.clientHeight < 12
          : pinned.current;
      observer?.disconnect();
      node.removeEventListener("scroll", remember);
      window.removeEventListener("resize", restore);
    };
  }, []);
  useLayoutEffect(() => {
    const node = ref.current;
    if (!node || !pinned.current) return;
    const warning = error
      ? node.querySelector<HTMLElement>(".chatError")
      : null;
    if (warning && warning.offsetHeight > node.clientHeight - 40) {
      node.scrollTop +=
        warning.getBoundingClientRect().top -
        node.getBoundingClientRect().top -
        16;
      pinned.current = false;
    } else node.scrollTop = node.scrollHeight;
  }, [count, busy, error]);
  return ref;
}
