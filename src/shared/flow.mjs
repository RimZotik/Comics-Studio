export function nextStep(stage, hasCover) {
  switch (stage) {
    case "idea":
      return "Утвердить идею";
    case "plan":
      return hasCover ? "Утвердить и рисовать" : "Утвердить и создать обложку";
    case "cover":
      return "Нарисовать первую страницу";
    default:
      return "Следующая страница";
  }
}
export function sources(cards, current) {
  return cards.filter((x) => x.id !== current && !x.private && x.cover);
}
export function wheel(deltaX, deltaY, grid, zoom) {
  if (grid || (zoom > 1 && Math.abs(deltaY) > Math.abs(deltaX))) return 0;
  const delta = Math.abs(deltaX) > Math.abs(deltaY) ? deltaX : deltaY;
  return Math.abs(delta) > 3 ? Math.sign(delta) : 0;
}
