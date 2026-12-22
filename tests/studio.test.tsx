import {Storyboard} from "../src/chat/Storyboard";
// @vitest-environment jsdom
import { it, expect, vi, beforeEach, afterEach } from "vitest";
import {
  render,
  screen,
  fireEvent,
  cleanup,
  waitFor,
} from "@testing-library/react";
import { Studio } from "../src/Studio";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    onDragDropEvent: async () => () => {},
    onResized: async () => () => {},
    isMaximized: async () => false,
  }),
}));
const click = (text: string) => fireEvent.click(screen.getByText(text));
beforeEach(() => {

  const book: any = {
    id: "a",
    title: "Пример",
    stage: "idea",
    pages: [],
    messages: [],
    assets: [],
    cover: "",
  };
  HTMLElement.prototype.scrollIntoView = vi.fn(async () => {});
  invoke.mockReset().mockImplementation(async (_, { d }) => {
    switch (d.op) {
      case "list":
        return [structuredClone(book)];
      case "status":
        return true;
      case "new":
        book.generateCover=d.generateCover;
        return structuredClone(book);
      case "get":
        return structuredClone(book);
      case "send":
        book.messages.push(
          { role: "user", text: d.text },
          { role: "ai", label: "Идея", text: "Завязка" },
        );
        return structuredClone(book);
      case "approve":
        if (book.stage === "idea") {
          book.stage = "plan";
          book.plan = ["кадр"];
          book.messages.push({
            role: "ai",
            label: "Раскадровка",
            text: "Сцена",
          });
        } else if (book.stage === "plan" && book.generateCover) {
          book.stage = "cover";
          book.cover = "art.png";
          book.messages.push({
            role: "ai",
            label: "Обложка",
            text: "Готовая обложка",
          });
        } else {
          book.stage = "pages";
          book.pages = ["1.png"];
          book.messages.push({
            role: "ai",
            label: "Страница",
            text: "Готовая страница",
          });
        }
        return structuredClone(book);
      case "media":
        return "data:image/png;base64,AA==";
    }
  });
});
afterEach(cleanup);
it("новый комикс и повторное переключение не убирают интерфейс", async () => {
  render(<Studio />);
  await screen.findByText("Пример");
  const first = screen.getByRole("textbox");
  fireEvent.click(screen.getByRole("button", { name: "Новый комикс" }));
  await waitFor(() => expect(screen.getByRole("textbox")).not.toBe(first));
  click("Пример");
  await screen.findByTitle("Удалить комикс");
  await waitFor(() => expect(screen.getAllByText("Пример").length).toBe(2));
  fireEvent.click(screen.getByRole("button", { name: "Новый комикс" }));
  await waitFor(() => expect(screen.getAllByText("Пример").length).toBe(1));
  expect(screen.getByText("С чего начнём?")).toBeTruthy();
});
it("сообщение, идея, план, обложка, страница, галерея", async () => {
  render(<Studio />);
  fireEvent.change(screen.getByRole("textbox"), {
    target: { value: "История" },
  });
  fireEvent.click(screen.getByLabelText("Генерировать обложку"));
  fireEvent.click(screen.getByTitle("Отправить"));
  for (const title of [
    "Утвердить идею",
    "Утвердить и создать обложку",
    "Нарисовать первую страницу",
  ])
    fireEvent.click(await screen.findByText(title));
  await screen.findByText("Готовая страница");
  fireEvent.click(screen.getByTitle("Галерея"));
  fireEvent.click(screen.getByTitle("Одна страница"));
  expect(screen.getByRole("textbox")).toBeTruthy();
});
it("ошибка CLI оставляет текст и позволяет повторить", async () => {
  render(<Studio />);
  await screen.findByText("Пример");
  invoke.mockRejectedValueOnce("Нет связи");
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "Тест" } });
  fireEvent.click(screen.getByTitle("Отправить"));
  await screen.findByText("Нет связи");
  expect((screen.getByRole("textbox") as HTMLTextAreaElement).value).toBe(
    "Тест",
  );
  fireEvent.click(screen.getByTitle("Отправить"));
  await screen.findByText("Завязка");
});
it("черновик нового комикса не исчезает при отправке в другой чат", async () => {
  render(<Studio />);
  await screen.findByText("Пример");
  fireEvent.change(screen.getByRole("textbox"), {
    target: { value: "Замысел" },
  });
  click("Пример");
  await waitFor(() => expect(screen.getAllByText("Пример").length).toBe(2));
  fireEvent.change(screen.getByRole("textbox"), {
    target: { value: "Другая идея" },
  });
  fireEvent.click(screen.getByTitle("Отправить"));
  await screen.findByText("Завязка");
  fireEvent.click(screen.getByRole("button", { name: "Новый комикс" }));
  await waitFor(() =>
    expect((screen.getByRole("textbox") as HTMLTextAreaElement).value).toBe(
      "Замысел",
    ),
  );
});
it("установка обложки не заменяет этап согласования идеи", async () => {
  render(<Studio />);
  await screen.findByText("Пример");
  invoke.mockResolvedValueOnce(null).mockResolvedValueOnce({
    id: "a",
    title: "Пример",
    stage: "idea",
    pages: [],
    messages: [{ role: "ai", label: "Обложка", text: "Загружена" }],
  });
  click("Пример");
  await screen.findByText("Загружена");
  expect(screen.queryByText("Утвердить идею")).toBeNull();
});
it("пустой инкогнито создаётся сразу закрытым без открытого проекта", async () => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  render(<Studio />);
  await screen.findByText("Пример");
  fireEvent.click(screen.getByTitle("Включить инкогнито"));
  invoke.mockResolvedValueOnce({
    id: "s",
    private: true,
    title: "Новый комикс",
    stage: "idea",
    pages: [],
    messages: [],
  });
  click("Включить");
  await screen.findByTitle("Выключить инкогнито");
  expect(
    invoke.mock.calls
      .map((c) => c[1].d)
      .filter((d) => d.op === "new" || d.op === "toggle"),
  ).toEqual([expect.objectContaining({ op: "new", private: true,generateCover:false })]);
});

async function openQueue(count = 3, stage = "pages", cover = "secret.png", hidden = true) {
  const b = {
    id: "s", updated: 1, title: "Тест", private: hidden, stage, cover, generateCover:true,
    pages: Array.from({length: count}, (_, i) => i + ".png"),
    plan: ["a","b","c","d","e"],
    messages: [{role: "ai", label: "Редактор", text: "Уже готово"}],
  };
  const requests: any[] = [];
  let failAt = -1;
  invoke.mockImplementation(async (_, {d}) => {
    if (d.op === "list") return [{id: b.id, title: "Скрытый", private: hidden}];
    if (d.op === "get") return structuredClone(b);
    if (d.op === "media") return "data:image/png;base64,AA==";
    if (d.op !== "approve") return true;
    requests.push(d);
    if (requests.length === failAt) throw "Лимит";
    if (b.stage === "plan" && !b.cover) {
      b.cover = "secret.png";
      b.stage = "cover";
    } else {
      b.pages.push(b.pages.length + ".png");
      b.stage = "pages";
    }
    b.updated++;
    return structuredClone(b);
  });
  render(<Studio />);
  fireEvent.click(await screen.findByText("Скрытый"));
  await screen.findByText("Уже готово");
  return {requests, fail: (n: number) => {failAt = n;}};
}
it("закрытая обложка не загружается даже при открытом чате", async () => {
  await openQueue(0, "cover");
  expect(screen.getByText("Скрытый")).toBeTruthy();
  expect(invoke.mock.calls.some(([, {d}]) => d.op === "media")).toBe(false);
  HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  fireEvent.click(screen.getByTitle("Изменить обложку"));
  await waitFor(() => expect(invoke.mock.calls.some(([, {d}]) => d.name === "secret.png")).toBe(true));
});
it("авто продолжает с четвёртой, даже если просмотр на первой", async () => {
  const q = await openQueue();
  click("Авто · 2 стр.");
  await screen.findByText("Изменить");
  expect(q.requests.map(d => [d.expectedPages, d.index, d.updated])).toEqual([[3,2,1],[4,3,2]]);
  expect(screen.queryByText(/Авто/)).toBeNull();
});
it("сбой не вызывает повторную трату лимита, продолжение с последней сохранённой", async () => {
  const q = await openQueue();
  q.fail(2);
  click("Авто · 2 стр.");
  await screen.findByText("Лимит");
  expect(q.requests.length).toBe(2);
  click("Авто · 1 стр.");
  await screen.findByText("Изменить");
  expect(q.requests.map(d => d.expectedPages)).toEqual([3,4,4]);
});
it("авто по плану создаёт обложку один раз", async () => {
  const q = await openQueue(0, "plan", "");
  fireEvent.click(screen.getByText(/Авто · 5 стр/));
  await screen.findByText("Изменить");
  expect(q.requests.map(d => d.expectedPages)).toEqual([0,0,1,2,3,4]);
});
it("стоп сохраняет текущую страницу и не запускает следующую", async () => {
  const q = await openQueue();
  const impl = invoke.getMockImplementation()!;
  let resume!: () => void;
  invoke.mockImplementationOnce(async (...args) => {
    await new Promise<void>(resolve => {resume = resolve;});
    return impl(...args);
  });
  click("Авто · 2 стр.");
  click("Стоп после шага");
  resume();
  await screen.findByText("Авто · 1 стр.");
  expect(q.requests.length).toBe(1);
});

const pager = () => document.querySelector(".pager")?.textContent?.replace(/\s/g,"");
it("обложка открывается первой и включена в галерею и отдельное окно", async () => {
  await openQueue(3, "pages", "front.png", false);
  expect(pager()).toBe("1/4");
  fireEvent.click(screen.getByTitle("Галерея"));
  expect(document.querySelectorAll(".sheet")).toHaveLength(4);
  fireEvent.click(document.querySelectorAll(".sheet")[2]);
  expect(pager()).toBe("3/4");
  fireEvent.click(screen.getByTitle("Открыть в отдельном окне"));
  expect(invoke.mock.calls.at(-1)?.[1].d.index).toBe(2);
  fireEvent.click(screen.getByTitle("Назад"));
  fireEvent.click(screen.getByTitle("Назад"));
  click("Авто · 2 стр.");
  await screen.findByText("Изменить");
  expect(pager()).toBe("1/6");
});
it("ручная генерация сохраняет выбор, сделанный во время ожидания", async () => {
  const q = await openQueue(3, "pages", "front.png", false);
  fireEvent.click(screen.getByTitle("Вперёд"));
  fireEvent.click(screen.getByTitle("Вперёд"));
  const impl = invoke.getMockImplementation()!;
  let release!: () => void;
  invoke.mockImplementationOnce(async (...args) => {
    await new Promise<void>(resolve => { release = resolve; });
    return impl(...args);
  });
  click("Следующая страница");
  fireEvent.click(screen.getByTitle("Назад"));
  release();
  await screen.findByText("Изменить");
  expect(q.requests[0].index).toBe(1);
  expect(pager()).toBe("2/5");
});
it("в инкогнито авто сохраняет выбранную страницу без обложки", async () => {
  await openQueue();
  expect(pager()).toBe("1/3");
  fireEvent.click(screen.getByTitle("Вперёд"));
  click("Авто · 2 стр.");
  await screen.findByText("Изменить");
  expect(pager()).toBe("2/5");
  expect(invoke.mock.calls.some(([, {d}]) => d.name === "secret.png")).toBe(false);
});
it("параллельные чаты, отмена только выбранного и возврат текста", async () => {
  HTMLDialogElement.prototype.showModal = function () { this.open = true; };
  const make = (id: string) => ({
    id, title: "Книга " + id, pages: [], messages: [] as any[], cover:"",stage:"idea",
  });
  const a = make("A"), b = make("B");
  const pending = new Map<string, {resolve: Function; reject: Function; token:string}>();
  const cancelled: string[] = [];
  invoke.mockImplementation(async (_, {d}) => {
    if (d.op === "list") return [a,b];
    if (d.op === "get") return structuredClone(d.id === "A" ? a : b);
    if (d.op === "send") return new Promise((resolve,reject) => pending.set(d.id,{resolve,reject,token:d.token}));
    if (d.op === "cancel") {
      const job = pending.get(d.id)!;
      if(job.token !== d.token) throw "Не тот запрос";
      cancelled.push(d.id);
      job.reject("Запрос остановлен");
      return true;
    }
  });
  render(<Studio />);
  const submit = async (id:string) => {
    fireEvent.click(await screen.findByText("Книга " + id));
    await waitFor(()=>expect(screen.getAllByText("Книга "+id)).toHaveLength(2));
    fireEvent.change(screen.getByRole("textbox"), {target:{value:"Запрос "+id}});
    fireEvent.click(screen.getByTitle("Отправить"));
    await screen.findByText("Стоп");
  };
  await submit("A");
  const field=screen.getByRole("textbox") as HTMLTextAreaElement;
  expect(field.disabled).toBe(false);
  fireEvent.change(field,{target:{value:"следующий запрос A"}});
  fireEvent.keyDown(field,{key:"Enter"});
  expect(invoke.mock.calls.filter(([, {d}])=>d.op==="send")).toHaveLength(1);
  await submit("B");
  expect(pending.size).toBe(2);
  click("Стоп");
  click("Продолжить работу");
  expect(cancelled).toEqual([]);
  click("Стоп");
  click("Остановить запрос");
  await screen.findByText("Запрос остановлен");
  expect(cancelled).toEqual(["B"]);
  expect((screen.getByRole("textbox") as HTMLTextAreaElement).value).toBe("Запрос B");
  a.messages.push({role:"ai",label:"Идея",text:"Ответ A"});
  pending.get("A")!.resolve(a);
  await waitFor(()=>expect(screen.queryByLabelText("В работе")).toBeNull());
  expect(screen.queryByText("Ответ A")).toBeNull();
  click("Книга A");
  await screen.findByText("Ответ A");
  expect((screen.getByRole("textbox") as HTMLTextAreaElement).value).toBe("следующий запрос A");
});
it("размер окна сохраняет место внутри сообщения и привязку к концу", async () => {
  render(<Studio />);
  await screen.findByText("Пример");
  const el=document.querySelector("article")!;
  const child=el.firstElementChild!;
  let h=400, message=800;
  Object.defineProperties(el,{clientHeight:{get:()=>h},clientWidth:{value:450},scrollHeight:{get:()=>message}});
  child.getBoundingClientRect=()=>({top:-el.scrollTop,bottom:message-el.scrollTop,height:message} as DOMRect);
  fireEvent.resize(window);
  el.scrollTop=200;
  fireEvent.scroll(el);
  h=500; message=600;
  fireEvent.resize(window);
  expect(el.scrollTop).toBe(150);
  h=400;message=800;
  fireEvent.resize(window);
  expect(el.scrollTop).toBe(200);
  el.scrollTop=400;
  fireEvent.scroll(el);
  h=300;message=900;
  fireEvent.resize(window);
  expect(el.scrollTop).toBe(900);
});

it("текст сразу в чате, поле пустое, а сохранённое сообщение остаётся после ошибки",async()=>{
  await openQueue();
  const impl=invoke.getMockImplementation()!;
  let reject!:Function, saved:any;
  invoke.mockImplementation(async (call,{d})=>{
    if(d.op==="send"){
      saved=await impl(call,{d:{op:"get"}});
      saved.messages.push({role:"user",text:d.text,request:d.token,assets:[]});
      return new Promise((_,r)=>{reject=r});
    }
    if(d.op==="get")return saved;
    return impl(call,{d});
  });
  const input=screen.getByRole("textbox") as HTMLTextAreaElement;
  fireEvent.change(input,{target:{value:"Проверка отправки"}});
  fireEvent.click(screen.getByTitle("Отправить"));
  expect(screen.getByLabelText("Отправленное сообщение").textContent).toContain("Проверка отправки");
  expect(input.value).toBe("");
  await waitFor(()=>expect(reject).toBeTruthy());
  reject("Ошибка сервиса");
  await screen.findByText("Ошибка сервиса");
  expect(document.querySelectorAll(".bubble")).toHaveLength(1);
  expect(input.value).toBe("Проверка отправки");
});
it("вставка PNG без текста и лимит 10",async()=>{
  await openQueue();
  const input=screen.getByRole("textbox");
  const file=new File(["data"],"clip.png",{type:"image/png"});
  fireEvent.paste(input,{clipboardData:{files:Array(11).fill(file)}});
  await screen.findByRole("alert");
  fireEvent.paste(input,{clipboardData:{files:Array(10).fill(file)}});
  await screen.findByTitle("Убрать снимок 10");
  invoke.mockImplementationOnce(()=>new Promise(()=>{}));
  fireEvent.click(screen.getByTitle("Отправить"));
  const request=invoke.mock.calls.at(-1)?.[1].d;
  expect(request.clips).toHaveLength(10);
  expect(request.text).toBe("");
  expect(screen.getByLabelText("Отправленное сообщение").querySelectorAll("img")).toHaveLength(10);
});
it("открытый PDF инкогнито требует отдельного согласия",async()=>{
  await openQueue();
  fireEvent.click(screen.getByTitle("Экспорт в PDF"));
  expect(invoke.mock.calls.some(([, {d}])=>d.op==="export")).toBe(false);
  click("Сохранить PDF");
  await screen.findByText(/PDF сохранён/);
  expect(invoke.mock.calls.some(([, {d}])=>d.op==="export"&&d.confirmed)).toBe(true);
});
it("подтверждение удаления останавливает задачу до удаления",async()=>{
  await openQueue();
  const impl=invoke.getMockImplementation()!;
  let reject!:Function;
  const sequence:string[]=[];
  invoke.mockImplementation(async (call,{d})=>{
    if(d.op==="approve")return new Promise((_,r)=>{reject=r;});
    if(d.op==="cancel"){sequence.push("cancel");reject("Стоп");return true;}
    if(d.op==="delete"){sequence.push("delete");expect(d.updated).toBe(1);return null;}
    return impl(call,{d});
  });
  click("Авто · 2 стр.");
  fireEvent.click(screen.getByTitle("Удалить комикс"));
  expect(sequence).toEqual([]);
  click("Удалить навсегда");
  await screen.findByText("С чего начнём?");
  expect(sequence).toEqual(["cancel","delete"]);
});
it("выключение инкогнито дожидается шага и приостанавливает авто",async()=>{
  const q=await openQueue();
  const impl=invoke.getMockImplementation()!;
  let resolve!:Function, version=0;
  invoke.mockImplementation(async(call,{d})=>{
    if(d.op==="approve")await new Promise(r=>{resolve=r});
    if(d.op==="toggle"){
      version=d.updated;
      return {...await impl(call,{d:{op:"get"}}),private:false};
    }
    return impl(call,{d});
  });
  click("Авто · 2 стр.");
  fireEvent.click(screen.getByTitle("Выключить инкогнито"));
  click("Выключить");
  expect(version).toBe(0);
  resolve();
  await screen.findByTitle("Включить инкогнито");
  expect(version).toBe(2);
  expect(q.requests.length).toBe(1);
});

it("план продолжения разрешает одну страницу или всю очередь после подтверждения",async()=>{
  const q=await openQueue();
  const impl=invoke.getMockImplementation()!;
  const b=await impl("studio",{d:{op:"get"}});
  b.continuation=true;
  b.messages.push({role:"ai",label:"Продолжение",text:"Новые сцены"});
  invoke.mockResolvedValueOnce(b);
  fireEvent.change(screen.getByRole("textbox"),{target:{value:"Дорисуй ещё 2 страницы"}});
  fireEvent.click(screen.getByTitle("Отправить"));
  await screen.findByText("Утвердить и рисовать одну");
  expect(q.requests.length).toBe(0);
  click("Авто · 2 стр.");
  await screen.findByText("Изменить");
  expect(q.requests.map(d=>d.expectedPages)).toEqual([3,4]);
});

it("по умолчанию после согласования появляется первая страница без обложки",async()=>{
  render(<Studio/>);
  await screen.findByText("Пример");
  expect((screen.getByLabelText("Генерировать обложку") as HTMLInputElement).checked).toBe(false);
  fireEvent.change(screen.getByRole("textbox"),{target:{value:"Парк"}});
  fireEvent.click(screen.getByTitle("Отправить"));
  fireEvent.click(await screen.findByText("Утвердить идею"));
  fireEvent.click(await screen.findByText("Утвердить и рисовать"));
  await screen.findByText("Готовая страница");
  expect(screen.queryByText("Готовая обложка")).toBeNull();
});
it("два скрытых чата и заготовка сохраняют независимые черновики, вложения, просмотр и прокрутку", async()=>{
  const make=(id:string)=>({id,private:true,title:"Проект "+id,pages:["a.png","b.png","c.png"],cover:"",stage:"pages",messages:[{role:"ai",label:"Страница",text:"Готово"}]});
  const books=[make("A"),make("B")];
  invoke.mockImplementation(async(_,{d})=>{
    if(d.op==="list")return books.map(({id})=>({id,private:true,title:"Скрытый"}));
    if(d.op==="get")return structuredClone(books.find(x=>x.id===d.id));
    if(d.op==="pick")return ["C:/sample.png"];
    if(d.op==="media")return "data:image/png;base64,AA==";
  });
  const input=()=>screen.getByRole("textbox") as HTMLTextAreaElement;
  const type=(value:string)=>fireEvent.change(input(),{target:{value}});
  const pick=async (n:number)=>{
    fireEvent.click(screen.getAllByText("Скрытый")[n]);
    await screen.findByText("Проект "+(n?"B":"A"));
  };
  render(<Studio/>);
  await screen.findAllByText("Скрытый");
  type("Будущий проект");
  fireEvent.click(screen.getByLabelText("Генерировать обложку"));
  await pick(0);
  type("Черновик A");
  input().setSelectionRange(2,5);
  fireEvent.click(screen.getByTitle(/Прикрепить файлы/));
  await screen.findByText("sample.png");
  fireEvent.click(screen.getByTitle("Вперёд"));
  fireEvent.click(screen.getByTitle("Размыть страницы"));
  const article=document.querySelector("article")!;
  Object.defineProperties(article,{clientHeight:{value:300},scrollHeight:{value:1800},clientWidth:{value:400}});
  article.scrollTop=432;
  fireEvent.scroll(article);
  await pick(1);
  expect(input().value).toBe("");
  expect(screen.queryByText("sample.png")).toBeNull();
  expect(pager()).toBe("1/3");
  type("Черновик B");
  fireEvent.click(screen.getByTitle("Галерея"));
  await pick(0);
  expect(input().value).toBe("Черновик A");
  expect(input().selectionStart).toBe(2);
  expect(screen.getByText("sample.png")).toBeTruthy();
  expect(pager()).toBe("2/3");
  expect(screen.getByTitle("Показать страницы")).toBeTruthy();
  expect(document.querySelector("article")!.scrollTop).toBe(432);
  await pick(1);
  expect(input().value).toBe("Черновик B");
  expect(document.querySelectorAll(".sheet")).toHaveLength(3);
  click("Новый комикс");
  await waitFor(()=>expect(input().value).toBe("Будущий проект"));
  expect((screen.getByLabelText("Генерировать обложку") as HTMLInputElement).checked).toBe(true);
});

it("работающий чат идёт первым, остальные по действиям автора, точка не исчезает под блюром", async()=>{
  const make=(id:string,sent:number)=>({id,sent,updated:1000-sent,title:id,private:false,cover:"",stage:"pages",messages:[{role:"ai",label:"Страница",text:"Готово"}],pages:["img.png"],plan:["a","b"],unread:true,waiting:true});
  const books=[make("Б",20),make("А",10)];
  invoke.mockImplementation(async (_,{d})=>{
    if(d.op==="list")return books;
    if(d.op==="get")return structuredClone(books.find(item=>item.id===d.id));
    if(d.op==="approve")return new Promise(()=>{});
    if(d.op==="media")return "data:image/png;base64,AA==";
  });
  render(<Studio/>);
  await screen.findByText("Б");
  click("А");
  await screen.findByText("Готово");
  fireEvent.click(screen.getByTitle("Размыть страницы"));
  click("Следующая страница");
  expect(document.querySelector(".book b")?.textContent).toBe("А");
  expect(screen.getAllByText("Ожидает действия")).toHaveLength(1);
  expect(screen.getAllByTitle("Есть непросмотренные страницы")).toHaveLength(2);
  expect(invoke.mock.calls.some(([, {d}])=>d.op==="media" && d.concealed)).toBe(true);
  expect(invoke.mock.calls.some(([, {d}])=>d.op==="seen")).toBe(false);
});

it("обновление входа Codex повторно проверяет CLI без потери текста",async()=>{
  render(<Studio/>);
  await screen.findByText("Готов");
  fireEvent.change(screen.getByRole("textbox"),{target:{value:"Неотправленная идея"}});
  invoke.mockResolvedValueOnce(false);
  fireEvent.click(screen.getByLabelText("Обновить статус Codex CLI"));
  await screen.findByText("Войдите");
  fireEvent.click(screen.getByLabelText("Обновить статус Codex CLI"));
  await screen.findByText("Готов");
  expect(invoke.mock.calls.filter(([, {d}])=>d.op==="status")).toHaveLength(3);
  expect((screen.getByRole("textbox") as HTMLTextAreaElement).value).toBe("Неотправленная идея");
});

it("страницы без двойной нумерации, кадры списком",()=>{
  const {container}=render(<Storyboard text={"24. Страница 14. Кадр 1: Утро. Кадр 2: Слышен поезд.\n25. Страница 15\n• Туман\n• 2. Звонок"}/>);
  expect([...container.querySelectorAll("strong")].map(x=>x.textContent)).toEqual(["Страница 14","Страница 15"]);
  expect(screen.getAllByRole("listitem").map(x=>x.textContent)).toEqual(["Утро.","Слышен поезд.","Туман","Звонок"]);
});
it("формат камеры и диалога в раскадровке",()=>{
  const {container}=render(<Storyboard text={'Страница 1\n• Герой идёт. Камера: крупный план. Анна говорит Борису: «Привет!»'}/>);
  expect(container.querySelector(".frameCamera")?.textContent).toBe("Камера: крупный план.");
  expect(container.querySelector(".frameDialogue")?.textContent).toBe("«Привет!»");
});
it("длинное сообщение об ошибке целиком в истории чата",async()=>{
  render(<Studio/>);
  await screen.findByText("Пример");
  const message="Длинный ответ. ".repeat(80)+"Конец";
  invoke.mockRejectedValueOnce(message);
  fireEvent.change(screen.getByRole("textbox"),{target:{value:"Проверка"}});
  fireEvent.click(screen.getByTitle("Отправить"));
  const alert=await screen.findByRole("alert");
  expect(alert.closest("article")).toBeTruthy();
  expect(alert.textContent).toContain(message);
  expect(document.querySelector("footer .warn")).toBeNull();
});
it("колесо движется постепенно и останавливается после переключения чата",async()=>{
  render(<Studio/>);
  await screen.findByText("Пример");
  const article=document.querySelector("article")!;
  Object.defineProperties(article,{clientHeight:{value:300},scrollHeight:{value:1900}});
  const callbacks=new Map<number,FrameRequestCallback>();
  let seq=0;
  vi.stubGlobal("requestAnimationFrame",(fn:FrameRequestCallback)=>{callbacks.set(++seq,fn);return seq;});
  vi.stubGlobal("cancelAnimationFrame",(id:number)=>callbacks.delete(id));
  try {
    fireEvent.wheel(article,{deltaY:120,ctrlKey:true});
    await waitFor(()=>expect(callbacks.size).toBe(0));
    fireEvent.wheel(article,{deltaY:120,cancelable:true});
    expect(article.scrollTop).toBe(0);
    const frame=callbacks.get(1)!;
    callbacks.delete(1);
    frame(performance.now()+16);
    expect(article.scrollTop).toBeGreaterThan(0);
    expect(article.scrollTop).toBeLessThan(210);
    click("Пример");
    await screen.findByTitle("Удалить комикс");
    await waitFor(()=>expect(callbacks.size).toBe(0));
  } finally {vi.unstubAllGlobals();}
});
it("показывает исходник для пометок и требует подтверждения удаления",async()=>{
 HTMLDialogElement.prototype.showModal=function(){this.open=true};
 await openQueue();
 fireEvent.click(screen.getByTitle("Красный маркер"));
 await screen.findByAltText("Исходная страница");
 expect(screen.getByText("Исправить по эскизу").closest("button")?.disabled).toBe(true);
 fireEvent.click(document.querySelector("dialog .close")!);
 fireEvent.click(screen.getByTitle("Удалить страницу"));
 click("Отмена");
 expect(invoke.mock.calls.some(([, {d}])=>d.op==="remove_page")).toBe(false);
 const prev=invoke.getMockImplementation()!;
 invoke.mockImplementation(async (call,{d})=>{
 const b=await prev(call,{d:{op:"get"}});
 if(d.op==="remove_page")return {...b,pages:b.pages.slice(1),removed:[{}],updated:2};
 if(d.op==="restore_page")return b;
 return prev(call,{d});
 });
 fireEvent.click(screen.getByTitle("Удалить страницу"));
 click("Удалить страницу");
 fireEvent.click(await screen.findByTitle("Вернуть удалённую страницу"));
 click("Восстановить");
 await waitFor(()=>expect(invoke.mock.calls.some(([, {d}])=>d.op==="restore_page"&&d.updated===2)).toBe(true));
});
it("ошибка предыдущего запроса не заменяет новый текст и снимок",async()=>{
 await openQueue();
 const impl=invoke.getMockImplementation()!;
 let reject!:Function;
 invoke.mockImplementation(async(call,{d})=>d.op==="send"?new Promise((_,r)=>{reject=r}):impl(call,{d}));
 const input=screen.getByRole("textbox") as HTMLTextAreaElement;
 fireEvent.change(input,{target:{value:"Запрос"}});
 fireEvent.click(screen.getByTitle("Отправить"));
 fireEvent.change(input,{target:{value:"Новая версия"}});
 fireEvent.paste(input,{clipboardData:{files:[new File(["data"],"clip.png",{type:"image/png"})]}});
 await screen.findByTitle("Убрать снимок 1");
 reject("Ошибка теста");
 await screen.findByText("Ошибка теста");
 expect(input.value).toBe("Новая версия");
 expect(screen.getByTitle("Убрать снимок 1")).toBeTruthy();
});
it("предложение блокирует авто до выбора без запуска генерации",async()=>{
 await openQueue();
 const impl=invoke.getMockImplementation()!;
 invoke.mockImplementation(async(call,{d})=>{
 const b=await impl(call,{d:{op:"get"}});
 if(d.op==="send")return {...b,proposal:["a","b","c","new"],updated:2};
 if(d.op==="accept_plan")return {...b,plan:["a","b","c","new"],updated:3};
 return impl(call,{d});
 });
 fireEvent.change(screen.getByRole("textbox"),{target:{value:"Новый план"}});
 fireEvent.click(screen.getByTitle("Отправить"));
 await screen.findByText("Принять план");
 expect(screen.queryByText(/Авто/)).toBeNull();
 click("Принять план");
 await screen.findByText("Авто · 1 стр.");
 expect(invoke.mock.calls.some(([, {d}])=>d.op==="approve")).toBe(false);
});
