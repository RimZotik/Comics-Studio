import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState } from "react";
import { Copy, Minus, Square, X, BookOpen } from "lucide-react";
// Window-local only. No chat content is written to browser storage.
export type ViewState = {
  sketches?: Record<string, import("../reader/PageTools").Sketch>;
  text?: string;
  paths?: string[];
  clips?: string[];
  style?: string;
  edit?: boolean;
  caret?: [number, number];
  inputTop?: number;
  chatTop?: number;
  pinned?: boolean;
  coverPrompt?: string;
  generateCover?: boolean;
  page?: number;
  grid?: boolean;
  galleryTop?: number;
  blur?: boolean;
};
export type Card = {
  sent?: number;
  waiting?: boolean;
  unread?: boolean;
  id: string;
  title: string;
  cover: string;
  private: boolean;
  updated: number;
};
export type Book = Card & {
  pages: string[];
  removed?: unknown[];
  stage: string;
  generateCover?: boolean;
  plan?: string[];
  proposal?: string[];
  continuation?: boolean;
  focus?: number;
  messages: {
    role: string;
    label: string;
    text: string;
    request?: string;
    assets?: { name: string; file?: string }[];
  }[];
};
export type Run = (
  op: string,
  extra?: Record<string, unknown>,
  accepted?: () => void,
) => Promise<boolean>;
export const api = <T,>(op: string, args: object = {}) =>
  invoke<T>("studio", { d: { ...args, op } });
export const win = getCurrentWindow();
export function Art({
  id,
  name,
  small = false,
  concealed = false,
}: {
  id: string;
  name?: string;
  small?: boolean;
  concealed?: boolean;
}) {
  const [src, set] = useState("");
  useEffect(() => {
    let ok = true;
    set("");
    if (name)
      api<string>("media", { id, name, small, concealed })
        .then((x) => {
          if (ok) set(x);
        })
        .catch(() => {
          if (ok) set("error");
        });
    return () => {
      ok = false;
    };
  }, [id, name, small, concealed]);
  return !name ? (
    <BookOpen />
  ) : src === "error" ? (
    <small>Нет файла</small>
  ) : src ? (
    <img src={src} draggable={false} />
  ) : (
    <div className="loader" />
  );
}
export function Chrome() {
  const [max, set] = useState(false);
  useEffect(() => {
    const update = () => win.isMaximized().then(set);
    update();
    const l = win.onResized(update);
    return () => {
      l.then((f) => f());
    };
  }, []);
  return (
    <div className="controls">
      <button title="Свернуть" onClick={() => win.minimize()}>
        <Minus />
      </button>
      <button
        title={max ? "Восстановить" : "Развернуть"}
        onClick={() => win.toggleMaximize()}
      >
        {max ? <Copy /> : <Square />}
      </button>
      <button title="Закрыть" onClick={() => win.close()}>
        <X />
      </button>
    </div>
  );
}
