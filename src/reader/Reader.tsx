import { PageTools } from "./PageTools";
import { useSmoothWheel } from "../shared/useSmoothWheel";
import { wheel } from "../shared/flow.mjs";

import {
  Eye,
  EyeOff,
  GalleryVerticalEnd,
  Square,
  Expand,
  FolderOpen,
  FileDown,
  ChevronLeft,
  ChevronRight,
  Minus,
  Plus,
  PanelsTopLeft,
} from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Book, Art, Chrome, api, win, Run, ViewState } from "../shared";
export function hasVisibleCover(book?: Book) {
  return !!book?.cover && !book.private;
}

export default function Reader({
  run,
  busy = false,
  book,
  i,
  setI,
  external = false,
  initial = false,
  view,
  unread,
  viewed,
  initialBlur = false,
}: {
  book?: Book;
  run?: Run;
  busy?: boolean;
  i: number;
  setI: (i: number) => void;
  external?: boolean;
  initial?: boolean;
  view?: ViewState;
  unread?: boolean;
  viewed?: (id: string, unread: boolean) => void;
  initialBlur?: boolean;
}) {
  const [confirm, ask] = useState(false),
    [saving, save] = useState(false),
    [notice, note] = useState("");
  useLayoutEffect(() => {
    ask(false);
    note("");
  }, [book?.id, book?.private]);
  const active = useRef(book?.id);
  active.current = book?.id;
  async function exportPdf() {
    if (!book || saving) return;
    if (book.private && !confirm) return ask(true);
    ask(false);
    save(true);
    note("");
    try {
      const ok = await api("export", { id: book.id, confirmed: confirm });
      if (ok && active.current === book.id) note("PDF сохранён");
    } catch (e) {
      if (active.current === book.id) note(String(e));
    } finally {
      save(false);
    }
  }
  const [blur, hide] = useState(view?.blur ?? initialBlur);
  const [grid, toggle] = useState(view?.grid ?? initial),
    [zoom, scale] = useState(1);
  const ref = useRef<HTMLDivElement>(null),
    last = useRef(0),
    pages =
      book && hasVisibleCover(book)
        ? [book.cover, ...book.pages]
        : (book?.pages ?? []),
    n = pages.length;
  useSmoothWheel(ref, grid);
  const jump = (idx: number) => {
    if (idx < 0 || idx >= n) return;
    restoring.current = undefined;
    setI(idx);
    if (grid)
      ref.current?.children[idx]?.scrollIntoView({
        block: "start",
        behavior: window.matchMedia?.("(prefers-reduced-motion: reduce)")
          .matches
          ? "instant"
          : "smooth",
      });
  };
  const expand = () =>
    book && api("reader", { id: book.id, index: i, grid, blur });
  const restoring = useRef<number | undefined>(
    view?.grid ? view.galleryTop : undefined,
  );
  useLayoutEffect(() => {
    if (view) {
      view.grid = grid;
      view.blur = blur;
    }
  }, [grid, blur, view]);
  const restoreGallery = () => {
    const node = ref.current;
    if (!node || !grid) return;
    if (restoring.current !== undefined) node.scrollTop = restoring.current;
    else node.children[i]?.scrollIntoView({ block: "start" });
  };
  useLayoutEffect(() => {
    scale(1);
    if (grid) restoreGallery();
    return () => {
      restoring.current = undefined;
    };
  }, [book?.id, grid]);
  const onViewed = useRef(viewed);
  onViewed.current = viewed;
  const seen = useRef(new Set<string>()).current;
  useEffect(() => {
    const node = ref.current;
    if (
      !node ||
      !book ||
      blur ||
      !unread ||
      typeof IntersectionObserver === "undefined"
    )
      return;
    const visible = new Set<HTMLElement>();
    const check = () => {
      if (
        document.hidden ||
        !document.hasFocus() ||
        document.querySelector("dialog")
      )
        return;
      for (const panel of visible) {
        const name = panel.dataset.page;
        const img = panel.querySelector("img");
        if (!name || !img?.naturalWidth || seen.has(name)) continue;
        seen.add(name);
        api<boolean>("seen", { id: book.id, name })
          .then((value) => {
            if (value === false) onViewed.current?.(book.id, false);
          })
          .catch(() => seen.delete(name));
      }
    };
    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          const element = entry.target as HTMLElement;
          if (entry.isIntersecting && entry.intersectionRatio >= 0.25)
            visible.add(element);
          else visible.delete(element);
        }
      },
      { root: node, threshold: [0, 0.25] },
    );
    node.querySelectorAll("[data-page]").forEach((el) => observer.observe(el));
    const timer = setInterval(check, 450);
    return () => {
      observer.disconnect();
      clearInterval(timer);
    };
  }, [book?.id, book?.pages, i, grid, blur, unread]);
  useEffect(() => {
    function key(e: KeyboardEvent) {
      if (
        document.querySelector("dialog") ||
        e.target instanceof HTMLTextAreaElement ||
        e.target instanceof HTMLInputElement ||
        e.target instanceof HTMLSelectElement
      )
        return;
      if (e.key === "ArrowRight") jump(i + 1);
      if (e.key === "ArrowLeft") jump(i - 1);
      if (external && e.key === "Escape") win.close();
    }
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  });
  return (
    <section className={"reader " + (external ? "overlay" : "")}>
      {!external && (
        <header data-tauri-drag-region>
          <span className="readerTitle" data-tauri-drag-region>
            Страницы
          </span>
          {book && view && run && (
            <PageTools
              key={
                book.id +
                ":" +
                i +
                ":" +
                book.pages[i - Number(hasVisibleCover(book))]
              }
              book={book}
              view={view}
              run={run}
              busy={busy}
              index={i - Number(hasVisibleCover(book))}
              blur={blur}
            />
          )}
          <button
            title="Открыть папку комикса"
            disabled={!book}
            onClick={() => api("folder", { id: book?.id })}
          >
            <FolderOpen />
          </button>
          <button
            title="Экспорт в PDF"
            disabled={saving || !book || (!book.cover && !book.pages.length)}
            onClick={exportPdf}
          >
            <FileDown />
          </button>
          <Chrome />
        </header>
      )}
      {confirm && (
        <dialog
          ref={(el) => {
            if (el && !el.open) el.showModal();
          }}
          onCancel={() => ask(false)}
        >
          <h2>Экспортировать PDF?</h2>
          <p>
            Обложка и готовые страницы будут сохранены без шифрования вне
            библиотеки. Удаление комикса не удалит PDF.
          </p>
          <div className="actions">
            <button autoFocus onClick={() => ask(false)}>
              Отмена
            </button>
            <button className="primary" onClick={exportPdf}>
              Сохранить PDF
            </button>
          </div>
        </dialog>
      )}
      {notice && (
        <button className="pdfNote" onClick={() => note("")}>
          {notice} · Закрыть
        </button>
      )}
      <div
        ref={ref}
        className={
          "canvas " + (grid ? "grid " : "") + (blur ? "concealed" : "")
        }
        onLoadCapture={() => {
          if (grid && restoring.current !== undefined) restoreGallery();
        }}
        onPointerDown={() => {
          restoring.current = undefined;
        }}
        onScroll={(e) => {
          if (grid) {
            const node = e.currentTarget;
            if (
              restoring.current !== undefined &&
              node.scrollTop < restoring.current - 1
            )
              return;
            if (view) view.galleryTop = node.scrollTop;
            const index = Array.from(node.children).findIndex(
              (el) =>
                el.getBoundingClientRect().bottom >
                node.getBoundingClientRect().top + node.clientHeight * 0.35,
            );
            if (index >= 0 && index !== i) setI(index);
          }
        }}
        onWheel={(e) => {
          restoring.current = undefined;
          if (e.ctrlKey) return;
          const delta = wheel(e.deltaX, e.deltaY, grid, zoom);
          if (delta && Date.now() - last.current > 105) {
            last.current = Date.now();
            jump(i + delta);
          }
        }}
      >
        {!n ? (
          <div className="emptyPage">
            <PanelsTopLeft />
            <span>Здесь появятся страницы</span>
          </div>
        ) : (
          pages.map((name, k) =>
            grid || k === i ? (
              <div
                data-page={book!.pages.includes(name) ? name : undefined}
                className="sheet"
                key={name}
                style={{
                  width: zoom * 100 + "%",
                  height: grid ? "auto" : zoom * 100 + "%",
                }}
                onClick={() => {
                  if (grid) {
                    setI(k);
                    toggle(false);
                  } else if (!external) expand();
                  else scale(zoom > 1 ? 1 : 1.6);
                }}
              >
                <Art
                  key={String(blur)}
                  id={book!.id}
                  name={name}
                  concealed={blur}
                />
              </div>
            ) : null,
          )
        )}
      </div>
      <div className="bar">
        <div>
          <button
            title={blur ? "Показать страницы" : "Размыть страницы"}
            aria-pressed={blur}
            className={blur ? "chosen" : ""}
            onClick={() => hide(!blur)}
          >
            {blur ? <EyeOff /> : <Eye />}
          </button>
          {!external ? (
            <button
              title="Открыть в отдельном окне"
              disabled={!n}
              onClick={expand}
            >
              <Expand />
            </button>
          ) : (
            <>
              <button
                title="Уменьшить"
                onClick={() => scale(Math.max(0.5, zoom - 0.25))}
              >
                <Minus />
              </button>
              <button
                title="Увеличить"
                onClick={() => scale(Math.min(3, zoom + 0.25))}
              >
                <Plus />
              </button>
            </>
          )}
        </div>
        <div className="pager">
          <button title="Назад" disabled={i <= 0} onClick={() => jump(i - 1)}>
            <ChevronLeft />
          </button>
          {n ? i + 1 : 0}
          <span>/</span>
          {n}
          <button
            title="Вперёд"
            disabled={i + 1 >= n}
            onClick={() => jump(i + 1)}
          >
            <ChevronRight />
          </button>
        </div>
        <div className="modes">
          <button
            className={!grid ? "chosen" : ""}
            title="Одна страница"
            onClick={() => toggle(false)}
          >
            <Square />
          </button>
          <button
            title="Галерея"
            className={grid ? "chosen" : ""}
            onClick={() => toggle(true)}
          >
            <GalleryVerticalEnd />
          </button>
        </div>
      </div>
    </section>
  );
}
