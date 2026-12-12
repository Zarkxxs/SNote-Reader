import init, {DocumentSession} from './sdocx.js';
let note;
export async function openPages() {
  const [, response] = await Promise.all([init(), fetch('/note.sdocx')]);
  if (!response.ok) throw new Error('Note file unavailable');
  note = new DocumentSession(new Uint8Array(await response.arrayBuffer()));
  return note.page_count;
}
export function renderPage(page, theme, weight) {
  return new Blob([adjustInk(note.render_svg(page, theme), weight)], {type: 'image/svg+xml'});
}
function adjustInk(svg, multiplier) {
  if (multiplier === 1) return svg;
  // The renderer emits rounded line segments for pressure-sensitive pen strokes.
  return svg.replace(/<(?:line|polyline)\b[^>]*>/g, line => {
    if (!line.includes('stroke-linecap="round"') || line.includes('data-page-template')) return line;
    return line.replace(/stroke-width="([\d.]+)"/, (_, width) =>
      'stroke-width="' + (Number(width) * multiplier).toFixed(2) + '"');
  });
}
