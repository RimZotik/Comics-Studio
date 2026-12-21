import { useEffect, useRef, useState } from "react";
import { Highlighter, Trash2, Undo2, X, Check } from "lucide-react";
import { api, Book, Run, ViewState } from "../shared";

type Point = [number, number];
export type Sketch = { lines: Point[][]; text: string };
export function PageTools({
  book,
  index,
  run,
  busy,
  view,
  blur,
}: {
  book: Book;
  index: number;
  run: Run;
  busy: boolean;
  view: ViewState;
  blur: boolean;
}) {
  const [mode, show] = useState<"mark" | "remove" | "restore" | null>(null);
  const [src, load] = useState("");
  const [error, fail] = useState("");
  const name = book.pages[index];
  const cache = view.sketches ?? (view.sketches = {});
  const [sketch, set] = useState<Sketch>(
    cache[name] ?? { lines: [], text: "" },
  );
  const pen = useRef<number | null>(null);
  const change = (next: Sketch) => {
    cache[name] = next;
    set(next);
  };
  const close = () => {
    show(null);
    pen.current = null;
    load("");
    fail("");
  };
  useEffect(() => {
    if (mode !== "mark") return;
    let live = true;
    api<string>("media", { id: book.id, name })
      .then((url) => {
        if (live) load(url);
      })
      .catch((e) => {
        if (live) fail(String(e));
      });
    return () => {
      live = false;
    };
  }, [mode, name, book.id]);
  function point(e: React.PointerEvent<SVGSVGElement>): Point {
    const r = e.currentTarget.getBoundingClientRect();
    const clamp = (n: number) => Math.max(0, Math.min(1, n));
    return [
      clamp((e.clientX - r.left) / r.width),
      clamp((e.clientY - r.top) / r.height),
    ];
  }
  async function submit() {
    if (!mode) return;
    const action = mode;
    close();
    const ok = await run(
      action === "mark"
        ? "rewrite"
        : action === "remove"
          ? "remove_page"
          : "restore_page",
      {
        index,
        name,
        confirmed: true,
        updated: book.updated,
        ...(action === "mark"
          ? {
              strokes: sketch.lines,
              text: sketch.text.trim() || "Исправь рисунок по красному эскизу.",
            }
          : {}),
      },
    );
    if (ok && action === "mark") delete cache[name];
  }
  return (
    <>
      {book.removed?.length ? (
        <button
          disabled={busy}
          title="Вернуть удалённую страницу"
          onClick={() => show("restore")}
        >
          <Undo2 />
        </button>
      ) : null}
      <button
        title="Красный маркер"
        disabled={busy || blur || !name}
        onClick={() => show("mark")}
      >
        <Highlighter />
      </button>
      <button
        title="Удалить страницу"
        disabled={busy || !name}
        onClick={() => show("remove")}
      >
        <Trash2 />
      </button>
      {mode && (
        <dialog
          className={mode === "mark" ? "markerDialog" : ""}
          ref={(el) => {
            if (el && !el.open) el.showModal();
          }}
          onCancel={close}
        >
          <button title="Закрыть" className="close" onClick={close}>
            <X />
          </button>
          {mode === "mark" ? (
            <>
              <h2>Правка страницы {index + 1}</h2>
              <p>
                Рисуйте внутри нужных кадров. Красные линии увидит художник.
              </p>
              {error && <div className="warn">{error}</div>}
              {src && (
                <div className="sketchBoard">
                  <img src={src} draggable={false} alt="Исходная страница" />
                  <svg
                    viewBox="0 0 1000 1000"
                    preserveAspectRatio="none"
                    aria-label="Рисовать пометки"
                    onPointerDown={(e) => {
                      if (e.button !== 0 || pen.current !== null) return;
                      e.currentTarget.setPointerCapture(e.pointerId);
                      pen.current = e.pointerId;
                      const p = point(e);
                      change({ ...sketch, lines: [...sketch.lines, [p, p]] });
                    }}
                    onPointerMove={(e) => {
                      if (pen.current !== e.pointerId) return;
                      const lines = sketch.lines.slice();
                      lines[lines.length - 1] = [
                        ...lines[lines.length - 1],
                        point(e),
                      ];
                      change({ ...sketch, lines });
                    }}
                    onLostPointerCapture={() => {
                      pen.current = null;
                    }}
                  >
                    {sketch.lines.map((line, i) => (
                      <polyline
                        key={i}
                        points={line
                          .map(([x, y]) => x * 1000 + "," + y * 1000)
                          .join(" ")}
                        fill="none"
                        stroke="#ff2020"
                        strokeWidth="3"
                        vectorEffect="non-scaling-stroke"
                        strokeLinejoin="round"
                        strokeLinecap="round"
                      />
                    ))}
                  </svg>
                </div>
              )}
              <textarea
                spellCheck={!book.private}
                placeholder="Что изменить по эскизу?"
                value={sketch.text}
                onChange={(e) => change({ ...sketch, text: e.target.value })}
              />
              <div className="actions">
                <button
                  disabled={!sketch.lines.length}
                  onClick={() =>
                    change({ ...sketch, lines: sketch.lines.slice(0, -1) })
                  }
                >
                  <Undo2 />
                  Убрать штрих
                </button>
                <button
                  disabled={!src || !sketch.lines.length || busy}
                  className="primary"
                  onClick={submit}
                >
                  <Check />
                  Исправить по эскизу
                </button>
              </div>
            </>
          ) : (
            <>
              <h2>
                {mode === "remove"
                  ? "Удалить страницу " + (index + 1) + "?"
                  : "Вернуть страницу?"}
              </h2>
              <p>
                {mode === "remove"
                  ? "Страница и её пункт плана будут убраны. Остальные сдвинутся. Вернуть можно стрелкой в панели страниц."
                  : "Последняя удалённая страница и её описание вернутся на прежнее место."}
              </p>
              <div className="actions">
                <button autoFocus onClick={close}>
                  Отмена
                </button>
                <button className="primary" onClick={submit}>
                  {mode === "remove" ? "Удалить страницу" : "Восстановить"}
                </button>
              </div>
            </>
          )}
        </dialog>
      )}
    </>
  );
}
