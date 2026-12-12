import init, { DocumentSession } from './sdocx.js';

let note, url;
try {
  const [, file] = await Promise.all([init(), fetch('/note.sdocx')]);
  note = new DocumentSession(new Uint8Array(await file.arrayBuffer()));
  url = URL.createObjectURL(new Blob([note.render_svg(0, 'auto')], {type: 'image/svg+xml'}));
  const page = new Image();
  page.src = url;
  await page.decode();
  const canvas = document.createElement('canvas');
  canvas.width = 360;
  canvas.height = 300;
  const scale = Math.max(canvas.width / page.naturalWidth, canvas.height / page.naturalHeight);
  const ctx = canvas.getContext('2d');
  ctx.fillStyle = '#fff';
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  ctx.drawImage(page, (canvas.width - page.naturalWidth * scale) / 2, 0,
    page.naturalWidth * scale, page.naturalHeight * scale);
  NotePreview.save(canvas.toDataURL('image/jpeg', .82));
} catch {
  NotePreview.save('');
} finally {
  if (url) URL.revokeObjectURL(url);
  note?.free();
}
