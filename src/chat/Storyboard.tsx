type Page = { number: string; frames: string[] };

function splitPages(text: string) {
  const pages: Page[] = [];
  const notes: string[] = [];
  let page: Page | undefined;
  const lines = text.replace(/\r/g, "").replace(/\*\*/g, "").split("\n");
  const explicit = lines.some((line) =>
    /^\s*(?:\d+[.)]\s*)?страница\s*№?\s*\d+/iu.test(line),
  );
  for (const raw of lines) {
    let line = raw.trim().replace(/^#{1,4}\s*/, "");
    if (!line || /^план продолжения[.:]?$/iu.test(line)) continue;
    if (/^К отрисовке/iu.test(line)) {
      notes.push(line);
      page = undefined;
      continue;
    }
    const heading =
      line.match(/^(?:\d+[.)]\s*)?страница\s*№?\s*(\d+)\s*[.:\-–—]?\s*/iu) ??
      (!explicit ? line.match(/^(\d+)[.)]\s+/) : null);
    if (heading) {
      page = { number: heading[1], frames: [] };
      pages.push(page);
      line = line.slice(heading[0].length).trim();
    }
    if (!line) continue;
    if (!page) {
      notes.push(line);
      continue;
    }
    const frames = line.split(
      /(?:[•●▪]|(?:^|\s)(?:кадр|панель)\s*№?\s*\d+\s*[.):\-–—]?\s*)/iu,
    );
    for (const frame of frames) {
      const value = frame
        .trim()
        .replace(/^(?:[-–—]\s+|\d+[.)]\s+)/, "")
        .trim();
      if (value && !/^[-–—]$/.test(value)) page.frames.push(value);
    }
  }
  return { pages, notes };
}

function FrameText({line}:{line:string}) {
  const pattern=/((?:Камера|Ракурс|Крупность|План камеры|Композиция|Освещение)\s*:[^.!?;\n]+[.!?;]?|«[^»]+»|“[^”]+”|"[^"]+")/giu;
  return <>{line.split(pattern).map((part,i)=>{
    if (/^(Камера|Ракурс|Крупность|План камеры|Композиция|Освещение)\s*:/iu.test(part)) return <em className="frameCamera" key={i}>{part}</em>;
    if (/^(?:«|“|")/.test(part)) return <strong className="frameDialogue" key={i}>{part}</strong>;
    return part;
  })}</>;
}
export function Storyboard({ text }: { text: string }) {
  const { pages, notes } = splitPages(text);
  if (!pages.length) return <>{text}</>;
  return (
    <div className="storyboard">
      {pages.map(({ number, frames }, i) => (
        <div className="planPage" key={i}>
          <strong>Страница {number}</strong>
          <ul>
            {frames.map((line, k) => (
              <li key={k}><FrameText line={line}/></li>
            ))}
          </ul>
        </div>
      ))}
      {notes.map((line, k) => (
        <p key={k}>{line}</p>
      ))}
    </div>
  );
}
