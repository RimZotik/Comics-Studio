import { useRef } from "react";
import { useSmoothWheel } from "../shared/useSmoothWheel";
import {
  RefreshCw,
  LoaderCircle,
  Plus,
  Trash2,
  HatGlasses,
  BookOpen,
} from "lucide-react";
import { Art, Card, Book } from "../shared";
import logo from "../logo.png";
type Props = {
  cards: Card[];
  book?: Book;
  online?: boolean;
  onOpen: (id: string) => void;
  onDelete: (c: Card) => void;
  busy: boolean;
  working: Map<string, string>;
  check: () => void;
};
export default function Library({
  cards,
  book,
  online,
  onOpen,
  onDelete,
  busy,
  working,
  check,
}: Props) {
  const scroller = useRef<HTMLElement>(null);
  useSmoothWheel(scroller);
  return (
    <aside>
      <div className="brand" data-tauri-drag-region>
        <img src={logo} draggable={false} />
        Comics Studio
      </div>
      <button
        className="primary create"
        onClick={() => onOpen("")}
        disabled={busy}
      >
        <Plus />
        Новый комикс
      </button>
      <h3>Мои комиксы</h3>
      <nav ref={scroller}>
        <div className="shelf">
          {cards.map((row) => {
            const active = book?.id === row.id,
              c = active ? book! : row;
            return (
              <div key={row.id} className={"tile " + (active ? "active" : "")}>
                <button
                  className="book"
                  disabled={busy && !active}
                  title={c.private ? "Скрытый" : c.title}
                  onClick={() => onOpen(row.id)}
                >
                  <span
                    className={
                      "portrait " + (c.private || !c.cover ? "placeholder" : "")
                    }
                  >
                    {c.private ? (
                      <HatGlasses />
                    ) : (
                      <Art id={c.id} name={c.cover} small />
                    )}
                    {row.unread && (
                      <span
                        className="unreadDot"
                        title="Есть непросмотренные страницы"
                        aria-label="Есть непросмотренные страницы"
                      />
                    )}
                    {!working.has(row.id) && row.waiting && (
                      <span className="jobBadge awaiting">
                        Ожидает действия
                      </span>
                    )}
                    {working.has(row.id) && (
                      <span className="jobBadge" role="status">
                        <LoaderCircle aria-label="В работе" className="spin" />
                        {working.get(row.id)}
                      </span>
                    )}
                  </span>
                  <span className="caption">
                    {c.private && <HatGlasses />}
                    <b>{c.private ? "Скрытый" : c.title}</b>
                  </span>
                </button>
                {(!row.private || active || working.has(row.id)) && (
                  <button
                    disabled={busy}
                    className="trash"
                    title="Удалить комикс"
                    onClick={() => onDelete(c)}
                  >
                    <Trash2 />
                  </button>
                )}
              </div>
            );
          })}
        </div>
        {!cards.length && (
          <div className="none">
            <BookOpen />
            Здесь появятся ваши комиксы
          </div>
        )}
      </nav>
      <div className="status" aria-live="polite">
        <i className={online ? "ok" : ""} />
        Codex CLI{" "}
        <small>
          {online === undefined ? "Проверка" : online ? "Готов" : "Войдите"}
        </small>
        <button
          className="refreshLogin"
          aria-label="Обновить статус Codex CLI"
          title="Проверить авторизацию после смены аккаунта Codex CLI"
          disabled={online === undefined}
          onClick={check}
        >
          <RefreshCw className={online === undefined ? "spin" : ""} />
        </button>
      </div>
    </aside>
  );
}
