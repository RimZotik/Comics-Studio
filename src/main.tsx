import { createRoot } from "react-dom/client";
import { Component, type ReactNode } from "react";
import { Studio } from "./Studio";
import { win } from "./shared";
class Recovery extends Component<{ children: ReactNode }, { failed: boolean }> {
  state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  render() {
    if (!this.state.failed) return this.props.children;
    return (
      <section className="recovery">
        <h1>Не удалось отобразить редактор</h1>
        <p>
          Откройте редактор заново. Сохранённые комиксы останутся в библиотеке.
        </p>
        <div className="actions">
          <button
            className="primary"
            onClick={() => this.setState({ failed: false })}
          >
            Открыть редактор
          </button>
          <button onClick={() => location.reload()}>Перезагрузить окно</button>
          <button onClick={() => win.close()}>Закрыть</button>
        </div>
      </section>
    );
  }
}
createRoot(document.getElementById("root")!).render(
  <Recovery>
    <Studio />
  </Recovery>,
);
