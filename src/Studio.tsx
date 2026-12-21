import { useEffect, useRef, useState } from "react";
import { Upload, Sparkles, X, LockKeyhole } from "lucide-react";
import { api, Art, Book, Card, Run, ViewState } from "./shared";
import Library from "./library/Library";
import Reader, { hasVisibleCover } from "./reader/Reader";
import { Chat } from "./chat/Chat";
import "./theme.css";
const params = new URLSearchParams(location.search);
type Task = {
  token: string;
  op: string;
  label: string;
  pause?: boolean;
  stopping?: boolean;
  latest?: Book;
  after?: "delete" | "toggle";
  request: Record<string, unknown>;
};
export function Studio() {
  const reader = params.get("reader");
  const [cards, items] = useState<Card[]>([]),
    [book, open] = useState<Book>(),
    [i, page] = useState(Number(params.get("i") || 0)),
    [online, status] = useState<boolean>(),
    [, redraw] = useState(0),
    [error, fail] = useState(""),
    [modal, show] = useState(""),
    [target, remove] = useState<Card>(),
    [desc, type] = useState(""),
    [session, reset] = useState(0);
  const states = useRef(new Map<string, ViewState>()).current;
  const key = book?.id ?? "blank";
  if (!states.has(key)) states.set(key, {});
  const view = states.get(key)!;
  view.page = i;
  const touched = useRef(new Map<string, number>()).current;
  const storyIndex = Math.max(0, i - Number(hasVisibleCover(book)));
  const jobs = useRef(new Map<string, Task>()).current;
  const errors = useRef(new Map<string, string>()).current;
  const selected = useRef("blank");
  const switching = useRef(false);
  const revision = useRef(0);
  const render = () => redraw((n) => n + 1);
  const current = jobs.get(book?.id ?? "blank");
  const busy =
    current?.after === "toggle"
      ? "Сменю режим после текущего шага…"
      : (current?.label ?? "");
  const canStop =
    current &&
    !current.after &&
    ["approve", "auto", "send", "cover", "rewrite"].includes(current.op);
  const refresh = async () => {
    const version = ++revision.current;
    const rows = await api<Card[]>("list");
    if (version === revision.current) items(rows);
  };
  const loginRevision = useRef(0);
  const check = async (manual = false) => {
    const version = ++loginRevision.current;
    if (manual) status(undefined);
    const ok = await api<boolean>("status").catch(() => false);
    if (version === loginRevision.current) status(ok);
  };
  useEffect(() => {
    if (reader) {
      api<Book>("get", { id: reader })
        .then(open)
        .catch((e) => fail(String(e)));
      return;
    }
    check();
    refresh().catch((e) => fail(String(e)));
    const h = setInterval(check, 60000);
    const focus = () => {
      void refresh().catch(() => {});
    };
    window.addEventListener("focus", focus);
    return () => {
      clearInterval(h);
      window.removeEventListener("focus", focus);
    };
  }, []);
  async function select(id: string) {
    if (switching.current || jobs.has("blank") || (id && id === book?.id))
      return;
    switching.current = true;
    try {
      await api("lock");
      const pending = jobs.get(id);
      const saved = id ? await api<Book>("get", { id }) : undefined;
      selected.current = id || "blank";
      const chosen = pending?.latest ?? saved;
      open(chosen);
      const n = (chosen?.pages.length ?? 0) + Number(hasVisibleCover(chosen));
      page(Math.min(states.get(id || "blank")?.page ?? 0, Math.max(0, n - 1)));
      reset((x) => x + 1);
      fail(errors.get(id) ?? "");
      show("");
      type("");
      remove(undefined);
    } catch (e) {
      fail(String(e));
    } finally {
      switching.current = false;
    }
  }
  async function stop(task: Task, id = selected.current) {
    show("");
    if (jobs.get(id) !== task || task.stopping) return;
    task.stopping = true;
    task.pause = true;
    render();
    try {
      for (let attempt = 0; attempt < 6 && jobs.get(id) === task; attempt++) {
        if (await api<boolean>("cancel", { id, token: task.token })) return;
        await new Promise((resolve) => setTimeout(resolve, 100));
      }
      if (jobs.get(id) === task)
        throw new Error("Не удалось остановить запрос. Попробуйте ещё раз.");
    } catch (e) {
      task.stopping = false;
      task.after = undefined;
      if (selected.current === id && jobs.get(id) === task) fail(String(e));
      render();
    }
  }
  async function finish(id: string, task: Task, op: "delete" | "toggle") {
    task.label = op === "delete" ? "Удаляю…" : "Меняю режим…";
    task.op = op;
    render();
    const latest = await api<Book>("get", { id });
    if (latest.id !== id) throw new Error("Комикс не найден");
    const result = await api<Book>(op, {
      id,
      confirmed: true,
      updated: latest.updated,
    });
    if (op === "delete") {
      states.delete(id);
      touched.delete(id);
    }
    errors.delete(id);
    if (selected.current === id) {
      fail("");
      if (op === "delete") {
        selected.current = "blank";
        open(undefined);
        page(0);
        reset((n) => n + 1);
      } else {
        open(result);
        if (latest.pages.length)
          page((n) =>
            Math.max(
              0,
              n +
                Number(hasVisibleCover(result)) -
                Number(hasVisibleCover(latest)),
            ),
          );
      }
    }
  }
  async function confirmAction(op: "delete" | "toggle") {
    const id = op === "delete" ? target?.id : book?.id;
    const task = id ? jobs.get(id) : undefined;
    if (id && task) {
      if (
        task.after === "delete" ||
        task.op === "delete" ||
        (op === "toggle" && (task.after || task.op === "toggle"))
      ) {
        show("");
        return;
      }
      task.after = op;
      task.pause = true;
      show("");
      if (op === "delete") await stop(task, id);
      render();
      return;
    }
    await run(op, { confirmed: true, updated: book?.updated });
  }
  const run: Run = async (op, extra = {}, accepted) => {
    let id = (op === "delete" ? target?.id : book?.id) ?? "blank";
    if (
      switching.current ||
      jobs.has(id) ||
      selected.current !== (book?.id ?? "blank")
    )
      return false;
    const sent = Date.now();
    if (
      ["send", "approve", "auto", "cover", "upload", "rewrite"].includes(op) &&
      id !== "blank"
    )
      touched.set(id, sent);
    const task: Task = {
      op,
      token: crypto.randomUUID(),
      label: "",
      request: extra,
    };
    jobs.set(id, task);
    accepted?.();
    const wait = (label: string) => {
      task.label = label;
      render();
    };
    errors.delete(id);
    fail("");
    show("");
    wait(
      op === "approve" && book?.stage === "idea"
        ? "Готовлю раскадровку…"
        : op === "send"
          ? "Codex обдумывает ответ…"
          : op === "rewrite"
            ? "Исправляю по эскизу…"
            : op === "cover" || op === "approve"
              ? op === "cover" ||
                (book?.stage === "plan" && book.generateCover && !book.cover)
                ? "Рисую обложку…"
                : `Рисую страницу ${(book?.pages.length ?? 0) + 1}…`
              : "Сохраняю…",
    );
    try {
      let active = book;
      if (op === "auto") {
        if (!active || !["plan", "cover", "pages"].includes(active.stage))
          return false;
        const total = active.plan?.length ?? 0;
        while (!task.pause && active.pages.length < total) {
          const done = active.pages.length;
          const cover =
            active.stage === "plan" &&
            active.generateCover === true &&
            !active.cover;
          wait(
            cover
              ? "Авто · рисую обложку…"
              : `Авто · страница ${done + 1} из ${total}`,
          );
          const next: Book = await api<Book>("approve", {
            id: active.id,
            index: Math.max(0, done - 1),
            token: task.token,
            sent,
            expectedPages: done,
            updated: active.updated,
            style: extra.style,
          });
          if (
            next.id !== active.id ||
            next.plan?.length !== total ||
            (cover
              ? !next.cover ||
                next.stage !== "cover" ||
                next.pages.length !== done
              : next.pages.length !== done + 1 || next.stage !== "pages")
          )
            throw new Error(
              "План или результат изменился. Откройте комикс заново.",
            );
          active = next;
          task.latest = next;
          if (selected.current === id) {
            if (cover && !active.private && done > 0)
              page((current) => current + 1);
            open(next);
            if (!cover)
              items((old) =>
                old.map((c) => (c.id === id ? { ...c, unread: true } : c)),
              );
          }
        }
      } else if (op === "delete" && target) {
        await api(op, {
          id: target.id,
          updated: (await api<Book>("get", { id: target.id })).updated,
          confirmed: true,
        });
        states.delete(target.id);
        touched.delete(target.id);
        if (target.id === selected.current) {
          selected.current = "blank";
          open(undefined);
          reset((x) => x + 1);
          page(0);
        }
      } else {
        if (!active) {
          active = await api<Book>("new", {
            private: op === "toggle" && extra.confirmed === true,
            generateCover: !!view.generateCover,
            sent,
          });
          states.set(active.id, view);
          states.delete("blank");
          touched.set(active.id, sent);
          jobs.delete("blank");
          id = active.id;
          selected.current = id;
          jobs.set(id, task);
          render();
          const created = active;
          items((old) => [
            {
              id,
              title: created.private ? "Скрытый" : created.title,
              private: created.private,
              updated: created.private ? 0 : created.updated,
              cover: "",
            },
            ...old.filter((c) => c.id !== id),
          ]);
          open(active);
          if (op === "toggle") return true;
        }
        const updated = await api<Book>(op, {
          id: active.id,
          sent,
          index: storyIndex,
          token: task.token,
          ...extra,
        });
        task.latest = updated;

        if (selected.current !== id) return true;
        if (
          ["remove_page", "restore_page", "rewrite"].includes(op) ||
          (op === "send" &&
            updated.pages.some(
              (n, k) => active?.pages[k] && active.pages[k] !== n,
            ))
        ) {
          page(
            updated.pages.length
              ? (updated.focus ?? 0) + Number(hasVisibleCover(updated))
              : 0,
          );
        }
        // Keep the selected story page when a cover appears or becomes hidden.
        const shift =
          Number(hasVisibleCover(updated)) - Number(hasVisibleCover(active));
        if (shift && active.pages.length) {
          page((current) => Math.max(0, current + shift));
        }

        open(updated);
      }
      return true;
    } catch (e) {
      if (op === "send" && id !== "blank" && task.after !== "delete") {
        const saved = await api<Book>("get", { id }).catch(() => undefined);
        if (saved?.messages.at(-1)?.request === task.token) {
          task.latest = saved;
          if (selected.current === id) open(saved);
        }
      }
      if (selected.current === id && op === "cover" && task.stopping)
        show("cover");
      if (selected.current === id || op === "delete") fail(String(e));
      else {
        errors.set(id, String(e));
        if (
          op === "send" &&
          states.has(id) &&
          !view.text &&
          !view.paths?.length &&
          !view.clips?.length
        ) {
          view.text = String(extra.text ?? "");
          if (!task.latest) {
            view.paths = extra.paths as string[];
            view.clips = extra.clips as string[];
          }
        }
      }
      return false;
    } finally {
      if (task.after) {
        try {
          await finish(id, task, task.after);
        } catch (e) {
          if (selected.current === id || task.after === "delete")
            fail(String(e));
        }
      }
      jobs.delete(id);
      if (selected.current === id) show((m) => (m === "stop" ? "" : m));
      render();
      await refresh().catch(() => {});
    }
  };
  if (reader)
    return error ? (
      <div className="warn">{error}</div>
    ) : (
      <Reader
        book={book}
        i={i}
        setI={page}
        external
        unread
        initialBlur={params.get("blur") === "true"}
        initial={params.get("grid") === "true"}
      />
    );
  const priv = book?.private;
  return (
    <main>
      <Library
        cards={[...cards].sort(
          (a, b) =>
            Number(jobs.has(b.id)) - Number(jobs.has(a.id)) ||
            (touched.get(b.id) ?? b.sent ?? 0) -
              (touched.get(a.id) ?? a.sent ?? 0),
        )}
        book={book}
        busy={jobs.has("blank")}
        working={
          new Map(
            Array.from(jobs, ([id, t]) => [
              id,
              t.stopping
                ? "Остановка…"
                : t.after === "toggle"
                  ? "Смена режима…"
                  : t.label
                      .replace(
                        /^Авто · страница (\d+) из (\d+)$/,
                        "Рисую $1/$2",
                      )
                      .replace("Codex обдумывает ответ…", "Обдумываю…")
                      .replace("Готовлю раскадровку…", "Раскадровка…")
                      .replace("Авто · рисую обложку…", "Обложка…"),
            ]),
          )
        }
        onOpen={select}
        onDelete={(a) => {
          remove(a);
          show("delete");
        }}
        online={online}
        check={() => void check(true)}
      />
      <Chat
        view={view}
        key={session}
        b={book}
        busy={busy}
        stopping={!!current?.stopping}
        pause={
          current?.op === "auto" && !current.pause
            ? () => {
                current.pause = true;
                render();
              }
            : undefined
        }
        stop={canStop ? () => show("stop") : undefined}
        pending={
          current?.op === "send"
            ? { ...current.request, token: current.token }
            : undefined
        }
        error={error}
        index={storyIndex}
        cards={cards}
        run={run}
        modal={(m) => {
          if (!busy || m === "cover" || (m === "private" && canStop)) {
            type(view.coverPrompt ?? "");
            show(m);
          }
        }}
      />
      <Reader
        key={"reader-" + session}
        run={run}
        busy={!!busy}
        view={view}
        book={book}
        i={i}
        setI={page}
        unread={!!cards.find((c) => c.id === book?.id)?.unread}
        viewed={(id, unread) =>
          items((old) => old.map((c) => (c.id === id ? { ...c, unread } : c)))
        }
      />
      {modal && (
        <dialog
          className={modal === "cover" ? "cover-modal" : ""}
          ref={(el) => {
            if (el && !el.open) el.showModal();
          }}
          onCancel={() => show("")}
        >
          <button className="close" title="Закрыть" onClick={() => show("")}>
            <X />
          </button>
          {modal === "stop" && current ? (
            <>
              <h2>Остановить запрос?</h2>
              <p>
                Незавершённый ответ или рисунок может потеряться. Часть лимита
                Codex уже могла быть потрачена. Готовые страницы сохранятся.
              </p>
              <div className="actions">
                <button autoFocus onClick={() => show("")}>
                  Продолжить работу
                </button>
                <button className="primary" onClick={() => stop(current)}>
                  Остановить запрос
                </button>
              </div>
            </>
          ) : modal === "cover" ? (
            <>
              <h2>Обложка</h2>
              {book?.cover && (
                <div className="sample cover-preview">
                  <Art id={book.id} name={book.cover} />
                </div>
              )}
              <button
                className="wide"
                disabled={!!busy}
                onClick={async () => {
                  const files = await api<string[]>("pick");
                  if (files.length) run("upload", { paths: files.slice(0, 1) });
                }}
              >
                <Upload />
                Загрузить изображение
              </button>
              <textarea
                value={desc}
                onChange={(e) => {
                  view.coverPrompt = e.target.value;
                  type(e.target.value);
                }}
                placeholder="Опишите обложку или изменения…"
              />
              <button
                className="wide primary"
                disabled={!!busy || (!desc.trim() && !book?.messages.length)}
                onClick={() => run("cover", { text: desc })}
              >
                <Sparkles />
                {book?.cover ? "Создать новую версию" : "Сгенерировать"}
              </button>
            </>
          ) : modal === "delete" ? (
            <>
              <h2>Удалить комикс?</h2>
              {target && jobs.has(target.id) && (
                <p>
                  Остановлю текущую задачу и очередь этого комикса. Часть лимита
                  Codex уже могла быть потрачена.
                </p>
              )}
              <p>
                «{target?.title}» и вся папка с историей, вложениями и
                страницами будут удалены безвозвратно.
              </p>
              <div className="actions">
                <button autoFocus onClick={() => show("")}>
                  Отмена
                </button>
                <button
                  className="primary"
                  onClick={() => confirmAction("delete")}
                >
                  Удалить навсегда
                </button>
              </div>
            </>
          ) : (
            <>
              {busy && (
                <p>
                  Дождусь текущего шага, приостановлю очередь и переключу режим.
                </p>
              )}
              <h2>{priv ? "Выключить инкогнито?" : "Включить инкогнито?"}</h2>
              <p>
                {priv
                  ? "Название и обложка станут видны, файлы будут расшифрованы. Комикс можно будет выбрать как образец."
                  : "Название и обложка будут скрыты после выхода. Windows зашифрует файлы для вашей учётной записи. Отдельного пароля нет."}
              </p>
              <p>
                Codex CLI отправляет запросы и вложения в OpenAI. Временная
                сессия не гарантирует удаление серверных записей. Ранее
                сделанные копии останутся.
              </p>
              <div className="actions">
                <button autoFocus onClick={() => show("")}>
                  Отмена
                </button>
                <button
                  className="primary"
                  onClick={() => confirmAction("toggle")}
                >
                  <LockKeyhole />
                  {priv ? "Выключить" : "Включить"}
                </button>
              </div>
            </>
          )}
        </dialog>
      )}
    </main>
  );
}
