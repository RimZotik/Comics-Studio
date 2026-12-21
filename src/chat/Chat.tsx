import { useSmoothWheel } from "../shared/useSmoothWheel";
import { Storyboard } from "./Storyboard";
import { sources, nextStep } from "../shared/flow.mjs";

import { useReadingPosition } from "./useReadingPosition";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import {
  ListVideo,
  Lightbulb,
  ScrollText,
  Check,
  PenLine,
  HatGlasses,
  Paperclip,
  ArrowUp,
  X,
  LoaderCircle,
  ImagePlus,
  PanelTop,
  Palette,
  FileText,
  MessagesSquare,
} from "lucide-react";
import { api, win, Book, Card, Art, Run, ViewState } from "../shared";
export function Chat({
  view,
  b,
  cards,
  index,
  run,
  busy,
  stop,
  pause,
  pending,
  stopping,
  error,
  modal,
}: {
  view: ViewState;
  b?: Book;
  cards: Card[];
  index: number;
  run: Run;
  busy: string;
  stop?: () => void;
  pause?: () => void;
  pending?: Record<string, unknown>;
  stopping: boolean;
  error: string;
  modal: (m: string) => void;
}) {
  const [cover, setCover] = useState(
    view.generateCover ?? b?.generateCover ?? false,
  );
  const [msg, draft] = useState(view.text || ""),
    [paths, attach] = useState<string[]>(view.paths ?? []),
    [clips, setClips] = useState<string[]>(view.clips ?? []),
    [reading, read] = useState(false),
    [notice, notify] = useState(""),
    [style, setStyle] = useState(view.style ?? ""),
    [drag, highlight] = useState(false),
    [edit, editing] = useState(view.edit ?? false);
  useLayoutEffect(() => {
    Object.assign(view, {
      text: msg,
      paths,
      clips,
      style,
      edit,
      generateCover: cover,
    });
  }, [view, msg, paths, clips, style, edit, cover]);
  const input = useRef<HTMLTextAreaElement>(null),
    section = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    const field = input.current!;
    if (view.caret) field.setSelectionRange(...view.caret);
    field.scrollTop = view.inputTop ?? 0;
    return () => {
      view.caret = [field.selectionStart, field.selectionEnd];
      view.inputTop = field.scrollTop;
    };
  }, [view]);
  const refs = sources(cards, b?.id);
  const limit = paths.length + clips.length;
  const add = (a: string[]) => {
    const next = Array.from(new Set([...paths, ...a]));
    if (next.length + clips.length > 10)
      return notify("До 10 вложений. Выберите меньше файлов.");
    notify("");
    attach(next);
  };
  async function paste(e: React.ClipboardEvent) {
    const files = Array.from(e.clipboardData.files).filter((f) =>
      /^image\/(png|jpeg|webp)$/.test(f.type),
    );
    if (!files.length || reading) return;
    e.preventDefault();
    if (files.length + limit > 10) return notify("До 10 вложений за раз.");
    if (files.some((f) => f.size > 20 * 1024 * 1024))
      return notify("Снимок больше 20 МБ.");
    read(true);
    notify("");
    try {
      const images = await Promise.all(
        files.map(
          (f) =>
            new Promise<string>((resolve, reject) => {
              const reader = new FileReader();
              reader.onload = () => resolve(String(reader.result));
              reader.onerror = () => reject(reader.error);
              reader.readAsDataURL(f);
            }),
        ),
      );
      setClips((old) => [...old, ...images]);
    } catch {
      notify("Не удалось вставить снимок.");
    } finally {
      read(false);
    }
  }
  const drop = useRef(add);
  drop.current = reading ? () => {} : add;
  useEffect(() => {
    const un = win.onDragDropEvent(({ payload: p }) => {
      if (p.type === "leave") {
        highlight(false);
        return;
      }
      const r = section.current?.getBoundingClientRect(),
        x = p.position.x / devicePixelRatio,
        y = p.position.y / devicePixelRatio;
      const inside =
        !!r &&
        x >= r.left &&
        x <= r.right &&
        y >= r.top &&
        y <= r.bottom &&
        !document.querySelector("dialog");
      highlight(inside && p.type !== "drop");
      if (inside && p.type === "drop") drop.current(p.paths);
    });
    return () => {
      un.then((fn) => fn());
    };
  }, []);
  const latest = b?.messages.at(-1);
  const retry = latest?.role === "user" && latest.request && !busy;
  const article = useReadingPosition(b?.messages.length, busy, error, view);
  useSmoothWheel(article);
  const lastRequest = useRef(pending);
  useLayoutEffect(() => {
    const prior = lastRequest.current;
    if (prior && !pending && error && !msg && !limit && !reading) {
      draft(String(prior.text ?? ""));
      if (!b?.messages.some((m) => m.request === prior.token)) {
        attach((prior.paths as string[]) ?? []);
        setClips((prior.clips as string[]) ?? []);
      }
    }
    lastRequest.current = pending;
  }, [pending, error, b, msg, limit, reading]);
  const send = async (op = "send") => {
    if (busy || reading || (op === "send" && !msg.trim() && !limit)) return;
    const named = /как (?:в|у)|в стиле|стилистик/iu.test(msg)
      ? refs.find(
          (r) =>
            r.title.length > 2 &&
            msg.toLocaleLowerCase().includes(r.title.toLocaleLowerCase()),
        )?.id
      : undefined;
    const request = {
      text: msg.trim(),
      generateCover: cover,
      paths,
      clips,
      style: style || named,
      index,
    };
    await run(op, request, () => {
      if (op !== "send") return;
      draft("");
      attach([]);
      setClips([]);
      editing(false);
      notify("");
      if (article.current)
        article.current.scrollTop = article.current.scrollHeight;
    });
  };
  const hasIdea = b?.messages.some(
    (m) => m.role === "ai" && m.label === "Идея",
  );
  const progress =
    b?.stage === "pages" && b.pages.length >= (b.plan?.length ?? 0);
  const left = b ? (b.plan?.length ?? 0) - b.pages.length : 0;
  const next = b?.continuation
    ? "Утвердить и рисовать одну"
    : nextStep(b?.stage, !!b?.cover || !b?.generateCover);
  const icons: Record<string, typeof Lightbulb> = {
    Идея: Lightbulb,
    Раскадровка: ScrollText,
    Продолжение: ScrollText,
    Обложка: ImagePlus,
    Страница: PanelTop,
  };
  return (
    <section className="chat" ref={section} onPaste={paste}>
      <header data-tauri-drag-region>
        <button
          className="thumb"
          title="Изменить обложку"
          onClick={() => modal("cover")}
        >
          {b?.private ? (
            <HatGlasses />
          ) : b?.cover ? (
            <Art id={b.id} name={b.cover} small />
          ) : (
            <ImagePlus />
          )}
        </button>
        <strong data-tauri-drag-region>{b?.title || "Новый комикс"}</strong>
        <button
          className={"incog " + (b?.private ? "on" : "")}
          title={b?.private ? "Выключить инкогнито" : "Включить инкогнито"}
          disabled={!!busy && !stop}
          onClick={() => modal("private")}
        >
          <HatGlasses />
        </button>
      </header>
      <article ref={article}>
        {!b?.messages.length && !pending && !error && (
          <div className="intro">
            <div className="spark">
              <Lightbulb />
            </div>
            <h1>С чего начнём?</h1>
            <p>
              Расскажите о герое, мире или одной сцене.
              <br />
              Сначала согласуем идею, затем раскадровку.
            </p>
            {[
              "Ночной поезд останавливается на Луне",
              "В городе пропадают тени",
            ].map((t) => (
              <button
                disabled={!!busy}
                key={t}
                onClick={() => {
                  draft(t);
                  input.current?.focus();
                }}
              >
                <PenLine />
                {t}
              </button>
            ))}
          </div>
        )}
        {b?.messages.map((m, k) => {
          let Icon = icons[m.label] || MessagesSquare;
          return m.role === "user" ? (
            <div className="bubble" key={k}>
              {m.text}
              {m.assets?.map((a) => (
                <small key={a.file || a.name}>
                  {a.file?.endsWith(".png") && (
                    <Art id={b.id} name={a.file} small />
                  )}
                  {a.name}
                </small>
              ))}
            </div>
          ) : (
            <div className="reply" key={k}>
              <h4>
                <Icon />
                {m.label}
              </h4>
              {m.label === "Раскадровка" || m.label === "Продолжение" ? (
                <Storyboard text={m.text} />
              ) : (
                m.text
              )}
              {k === b.messages.length - 1 && !busy && !edit && !b.proposal && (
                <div className="actions">
                  {!progress && (b.stage !== "idea" || hasIdea) && (
                    <button
                      className="primary"
                      disabled={!!msg || !!limit || reading}
                      onClick={() => send("approve")}
                    >
                      <Check />
                      {next}
                    </button>
                  )}
                  {left > 0 && ["plan", "cover", "pages"].includes(b.stage) && (
                    <button
                      disabled={!!msg || !!limit || reading}
                      title="Рисовать по порядку до конца плана. Каждая страница расходует лимит Codex."
                      onClick={() => run("auto", { style })}
                    >
                      <ListVideo />
                      {b.stage === "plan"
                        ? (b.cover || !b.generateCover
                            ? "Утвердить и рисовать"
                            : "Утвердить и создать обложку") + " · "
                        : ""}
                      Авто · {left} стр.
                    </button>
                  )}
                  <button
                    onClick={() => {
                      editing(true);
                      input.current?.focus();
                    }}
                  >
                    <PenLine />
                    Изменить
                  </button>
                </div>
              )}
            </div>
          );
        })}
        {retry && (
          <div className="actions">
            <button
              disabled={!!limit || !!msg}
              onClick={() => {
                draft(latest.text);
                input.current?.focus();
              }}
            >
              Уточнить запрос
            </button>
            <button
              disabled={!!limit || (!!msg && msg !== latest.text)}
              onClick={() => {
                draft("");
                run("send", {
                  text: latest.text,
                  retry: latest.request,
                  index,
                  style,
                });
              }}
            >
              Повторить с вложениями
            </button>
          </div>
        )}
        {pending &&
          !pending.retry &&
          !b?.messages.some(
            (m) => !!m.request && m.request === pending.token,
          ) && (
            <div className="bubble" aria-label="Отправленное сообщение">
              {String(pending.text ?? "")}
              {((pending.paths as string[]) ?? []).map((path) => (
                <small key={path}>{path.split(/[\\/]/).pop()}</small>
              ))}
              {((pending.clips as string[]) ?? []).map((src, i) => (
                <img key={i} src={src} alt={"Снимок " + (i + 1)} />
              ))}
            </div>
          )}
        {error && (
          <div role="alert" className="reply chatError">
            <h4>Ответ Codex CLI</h4>
            <div>{error}</div>
          </div>
        )}
        {b?.proposal && !busy && (
          <div className="reply">
            <p>
              Заменить план со страницы {b.pages.length + 1}? Готовые рисунки
              сохранятся.
            </p>
            <div className="actions">
              <button
                className="primary"
                onClick={() => run("accept_plan", { updated: b.updated })}
              >
                <Check />
                Принять план
              </button>
              <button onClick={() => run("keep_plan", { updated: b.updated })}>
                Оставить прежний
              </button>
            </div>
          </div>
        )}
      </article>
      <footer>
        {busy && (
          <div className="wait" role="status">
            <LoaderCircle className="spin" />
            <span>{busy}</span>
            {pause && <button onClick={pause}>Стоп после шага</button>}
            {stop && (
              <button disabled={stopping} onClick={stop}>
                {stopping ? "Останавливаю…" : "Стоп"}
              </button>
            )}
          </div>
        )}
        {b?.private && <small>Инкогнито · запросы отправляются в OpenAI</small>}
        {!b?.messages.length && !busy && (
          <label className="coverOption">
            <input
              type="checkbox"
              checked={cover}
              onChange={(e) => setCover(e.target.checked)}
            />
            Генерировать обложку
          </label>
        )}
        <div className="compose">
          {edit && (
            <button className="chip" onClick={() => editing(false)}>
              Уточнение
              <X />
            </button>
          )}
          {notice && <small role="alert">{notice}</small>}
          <div className="attachments">
            {clips.map((src, i) => (
              <button
                type="button"
                className="chip"
                key={i}
                title={"Убрать снимок " + (i + 1)}
                onClick={() => setClips((old) => old.filter((_, k) => k !== i))}
              >
                <img src={src} alt={"Снимок " + (i + 1)} />
                <X />
              </button>
            ))}
            {paths.map((p) => (
              <button
                className="chip"
                disabled={reading}
                key={p}
                onClick={() => attach(paths.filter((x) => x !== p))}
              >
                <FileText />
                {p.split(/[\\/]/).pop()}
                <X />
              </button>
            ))}
          </div>
          <textarea
            autoComplete="off"
            spellCheck={!b?.private}
            value={msg}
            ref={input}
            placeholder={
              busy
                ? "Черновик следующего сообщения…"
                : edit
                  ? "Что изменить?"
                  : b?.messages.length
                    ? "Напишите сообщение…"
                    : "Опишите идею комикса…"
            }
            onChange={(e) => draft(e.target.value)}
            onKeyDown={(e) => {
              if (
                !busy &&
                e.key === "Enter" &&
                !e.shiftKey &&
                !e.nativeEvent.isComposing
              ) {
                e.preventDefault();
                send();
              }
            }}
          />
          <div className="tools">
            <button
              disabled={reading}
              title="Прикрепить файлы · до 10, PNG, JPG, WebP, TXT, MD"
              onClick={async () => add(await api<string[]>("pick"))}
            >
              <Paperclip />
            </button>
            {refs.length > 0 && (
              <label
                className={style ? "selectedStyle" : ""}
                title="Взять стиль другого комикса"
              >
                <Palette />
                <select
                  aria-label="Образец стиля"
                  value={style}
                  onChange={(e) => setStyle(e.target.value)}
                >
                  <option value="">Как в…</option>
                  {refs.map((r) => (
                    <option key={r.id} value={r.id}>
                      {r.title}
                    </option>
                  ))}
                </select>
              </label>
            )}
            <button
              className="send primary"
              title="Отправить"
              disabled={!!busy || reading || (!msg.trim() && !limit)}
              onClick={() => send()}
            >
              <ArrowUp />
            </button>
          </div>
        </div>
      </footer>
      {drag && (
        <div className="drop">
          <Paperclip />
          Отпустите файлы здесь
        </div>
      )}
    </section>
  );
}
